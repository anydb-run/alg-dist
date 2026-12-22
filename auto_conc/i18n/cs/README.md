# auto_conc

Adaptivní konkurentní plánovač pro souběžná volání více rozhraní a více tokenů, běžící na jednjádrovém asynchronním runtimeu [hio](https://docs.rs/hio).

Skutečné limity upstreamové služby se v čase často dynamicky mění podle kvót klíčů; pevný počet souběžností buď plýtvá propustností, buď opakovaně spouští omezování.

`auto_conc` nezávisle pro každý slot detekuje horní limit souběžnosti od `1`, hladce upravuje okno podle trendu zpoždění prvního byte a výsledku odpovědi a při omezení nebo trvalé neplatnosti přepíná a izoluje sloty.

## Použití

Linux výchoze povoluje `hio/uring`. Pokud aplikace současně povolí `hio/epoll` a jádro nebo kontejner zakáže `io_uring`, během běhu se automaticky přepne na `epoll`. Při použití pouze `epoll` musí aplikace vypnout výchozí funkce této knihovny a `hio` a povolit `hio/epoll`.

```rust
//! Ukázka adaptivního jedno-slotového plánování: získání nájemného, hlášení doby prvního byte, zpracování chladicího odstavy omezení a čtení snapshotu
//!
//! cargo run -p auto_conc --example sim

use std::{num::NonZeroU16, time::Duration};

use auto_conc::{Acquire, Cfg, Hub, Outcome, Prio, SlotSet};

#[hio::main]
async fn main() {
  let hub = Hub::with_cfg(
    2,
    Cfg {
      max_conc: NonZeroU16::new(64).unwrap(),
      ..Cfg::default()
    },
  );
  let mut avoid = SlotSet::new(2);

  // Vyžadování prvního dostupného slotu s prioritou New
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Při přijetí prvních platných dat odpovědi ihned nahlaste dobu prvního bytu
    lease.on_first_byte(Duration::from_millis(120));
    // Simulace spuštění omezení 429 na tomto slotu a získání doporučené chladicí doby
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // Při opakování přeskočte uchlazené sloty a okamžitě naplánujte na jiný zdravý slot
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::Retry, &avoid).await {
    let slot = lease.slot();
    lease.on_first_byte(Duration::from_millis(90));
    lease.settle(Outcome::Ok { tok: 420 });
    println!("retry succeeded on slot {slot}");
  }

  let snap = hub.snap();
  println!("peak={} cap={} tok={}", snap.peak, snap.cap, snap.tok);
}
```

Spuštění ukázky:

```bash
cargo run -p auto_conc --example sim
```

## Rozhraní

### Hub

Středisko adaptivního souběžného plánování více slotů.

- `Hub::new(slot_cnt, max_conc)`: vytvoří plánovač s výchozími parametry, zadaným počtem slotů a globálním limitem souběžnosti
- `Hub::with_cfg(slot_cnt, cfg)`: vytvoří plánovač s vlastním `Cfg`
- `acquire(prio, avoid)`: vyzve dostupné nájemné slotu podle priority, přeskočí sloty v `avoid`, vrací `Acquire`
- `snap()`: vrací globální agregační snapshot `HubSnap` (aktuální souběžnost, počet vstupujících toků, aktuální okno a `cap`, historický vrchol, počet ve frontě, počet živých slotů, kumulativní počet tokenů)
- `slot_snap(slot)`: vrací snapshot `SlotSnap` zadaného slotu

### Cfg a DEFAULT_MAX

Konfigurace parametrů plánovače:

- `DEFAULT_MAX`: výchozí globální limit souběžnosti `4096` (jediný slot stále detekuje od `1`)
- `max_conc`: celkový globální limit souběžnosti
- `probe_step`: minimální interval mezi rozšířeními okna, platný při potvrzených a zdravých datech (výchozí hodnota `1s`; nastavení na `0` znamená rozšiřování čistě dle rytmu příchozích prvních bytů)
- `base_cool` / `max_cool`: základní a maximální délka chladicího odstavy při omezení (výchozí `1s` až `30s`)
- `pace_gap`: minimální rozstup mezi po sobě následujícími pakety na stejném slotu (výchozí `25ms`)

### Acquire a Lease

- `Acquire::Lease(lease)`: půjčovný doklad (lease) získaného slotu; `slot()` vrací index slotu, `on_first_byte(ttft)` při přijetí prvních dat odpovědi obnoví referenci zpoždění a odemkne rychlé rozjíždění, `settle(outcome)` vyúčtuje aktuální žádost a vrátí pokyn k chlazení
- `Acquire::Exhausted`: žijí sloty, ale všechny jsou pokryty `avoid`
- `Acquire::AllDead`: všechny sloty byly trvale deaktivovány (nebo počet slotů je `0`)

Pokud je `Lease` zahozen bez volání `settle`, kvóta se automaticky vrátí jako `Outcome::Abort`.

### Outcome

Zpětná vazba k vyúčtování požadavku:

- `Outcome::Ok { tok }`: požadavek úspěšný, kumulace počtu tokenů
- `Outcome::Congest { severity, retry_after, tok }`: omezení, přetížení nebo síťové fluktuace, spouští zpět okna a chlazení
- `Outcome::Abort`: lokální zrušení nebo selhání bez kongese, vrací pouze slot bez zmenšení okna
- `Outcome::Dead { code }`: trvalé neplatné ověření nebo kvóta (např. HTTP 401–403), trvale izoluje slot

### Prio, Phase a SlotSet

- `Prio`: tři úrovně přísné priority fronty požadavků, postupně `Retry` (opakování), `Cont` (pokračování více kol) a `New` (nový úkol)
- `Phase`: Fáze kongesci slotu, zahrnující `Idle`, `Fast` (rychlý start), `Probe`, `Cruise`, `Cool`, `Recover` a `Dead`
- `SlotSet`: kompaktní bitmapa sledující sloty již vyzkoušené jedním požadavkem, `<= 64` slotů zcela inline bez alokace na heapu

## Mechanismus

- Datově řízené rychlé rozjíždění: každý slot po odeslání první žádosti ze stavu `Idle` přejde do fáze `Fast` a startuje z hodnoty `1`; současně je v trvání maximálně `1` žádost bez platných dat. Hodnota se zvýší o `1` a další konkurence se propustí až po přijetí prvních dat odpovědi a uplynutí alespoň `probe_step` (výchozí `1` s, lze nastavit na `0`) od posledního rozšíření okna, dokud nenastane první kongesce nebo chyba.
- Ústup ukotvený do toku: jakákoli dočasná chyba ve fázi `Fast` nebo pozdější kongesce okamžitě ukončí rychlé rozjíždění a spustí ústup; chyby u souběžných žádostí téže generace odečtou okno jen jednou, dolní hranice se ukotví na počtu žádostí v toku, které již přijaly první data odpovědi, aby se zabránilo lavinovému zmenšování okna.
- Obnovení jedinou sondou: po skončení chlazení se přejde do fáze `Recover`, kde se propustí pouze `1` nepotvrzená žádost pro ověření obnovení výstupního proudu; po přijetí prvních dat odpovědi se přejde do fáze `Cruise` a odemkne se celé okno.
- Tříúrovňová O(1) fronta a jeden časovač: používá se slot slab a jediný časovač-buditel, při zrušení úkolu nebo vypršení časovače se Future O(1) odstraní, bez úniků v pozadí
