# auto_conc

Adaptívny paralelný plánovač pre súbezné volania viacerých rozhraní a viacerých tokenov, bežiaci na jednoroštovom asynchrónnom runtime [hio](https://docs.rs/hio).

Dejanski pragovi omejevanja pri nadrejenih storitvah se pogosto dinamično spreminjajo skozi čas in glede na kvoto ključa, zato fiksno število sočasnih klicev bodisi zapravlja prepustnost bodisi vedno znova sproža omejevanje.

`auto_conc` za vsako režo neodvisno od `1` naprej preizkuša zgornjo mejo sočasnosti, gladko prilagaja okno glede na trend zakasnitve prvega bajta in rezultate odziva ter ob omejevanju ali trajni okvari preklopi in izolira reže.

## Používanie

Linux má predvolene povolené `hio/uring`. Ak aplikácia zároveň povolí `hio/epoll` a jadro alebo kontajner zakážu `io_uring`, v čase behu sa automaticky prepne na `epoll`. Pri použití iba `epoll` musí aplikácia vypnúť predvolené vlastnosti tejto knižnice aj `hio` a povoliť `hio/epoll`.

```rust
//! Predstavitev prilagodljivega razporejanja z eno režo: pridobitev zakupa, poročanje o času do prvega bajta, obravnava ohlajanja zaradi omejevanja in branje posnetka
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

  // Z prioriteto New pridobi prvo razpoložljivo režo
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Ihneď nahlásiť čas prvej byty po prijatí prvých platných dát odozvy
    lease.on_first_byte(Duration::from_millis(120));
    // Simuliraj, da ta reža sproži omejevanje 429, in pridobi priporočeni čas ohlajanja
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("reža {slot} se je umaknila, ohladitev={wait:?}");
  }

  // Pri ponovnem poskusu preskoči ohlajene reže in takoj razporedi na drugo zdravo režo
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::Retry, &avoid).await {
    let slot = lease.slot();
    lease.on_first_byte(Duration::from_millis(90));
    lease.settle(Outcome::Ok { tok: 420 });
    println!("ponovni poskus je uspel na reži {slot}");
  }

  let snap = hub.snap();
  println!("vrh={} kapaciteta={} žetonov={}", snap.peak, snap.cap, snap.tok);
}
```

Zagon primera:

```bash
cargo run -p auto_conc --example sim
```

## Rozhranie

### Hub

Središče za prilagodljivo razporejanje sočasnosti z več režami.

- `Hub::new(slot_cnt, max_conc)`: ustvari razporejevalnik z privzetimi parametri, podanim številom rež in globalno zgornjo mejo sočasnosti
- `Hub::with_cfg(slot_cnt, cfg)`: ustvari razporejevalnik z uporabo `Cfg` po meri
- `acquire(prio, avoid)`: glede na prioriteto zaprosi za zakup razpoložljive reže, preskoči reže v `avoid` in vrne `Acquire`
- `snap()`: vrne globalni zbirni posnetek `HubSnap` (trenutna sočasnost, število vstopljenih tokov, trenutno okno in `cap`, najvišja zgodovinska vrednost, število v čakalni vrsti, število živih rež, skupno število žetonov)
- `slot_snap(slot)`: vrne posnetek `SlotSnap` za podano režo

### Cfg a DEFAULT_MAX

Konfiguracija parametrov razporejevalnika:

- `DEFAULT_MAX`: privzeta globalna zgornja meja sočasnosti `4096` (posamezna reža še vedno začne preizkušati od `1`)
- `max_conc`: skupna globalna zgornja meja sočasnosti
- `probe_step`: minimálny interval rozšírenia okna pri potvrdených dátach a zdravom stave (predvolané `1s`, pri nastavení na `0` sa okno rozširuje výhradne podľa rytmu príchodu prvej byty)
- `base_cool` / `max_cool`: osnovno in najdaljše trajanje ohlajanja zaradi omejevanja (privzeto od `1s` do `30s`)
- `pace_gap`: najmanjši razmik med zaporednimi pošiljanji v isti reži (privzeto `25ms`)

### Acquire a Lease

- `Acquire::Lease(lease)`: získaná licenca slotu; `slot()` vráti index slotu, `on_first_byte(ttft)` po prijatí prvých dát odozvy obnoví základňu latencie a odemkne rýchly štart rozširovania okna, `settle(outcome)` ukončí túto požiadavku a vráti informáciu o chladení
- `Acquire::Exhausted`: obstajajo še žive reže, vendar so vse pokrite z `avoid`
- `Acquire::AllDead`: vse reže so trajno onemogočene (ali je število rež `0`)

`Lease` ob zavrženju pred klicem `settle` samodejno vrne kvoto v skladu z `Outcome::Abort`.

### Outcome

Povratne informacije o zaključku zahteve:

- `Outcome::Ok { tok }`: zahteva uspe in akumulira število žetonov
- `Outcome::Congest { severity, retry_after, tok }`: omejevanje, preobremenitev ali omrežno nihanje, ki sproži zmanjšanje okna in ohlajanje
- `Outcome::Abort`: lokalna prekinitev ali ne-kongestijska napaka; vrne samo režo, okna ne skrči
- `Outcome::Dead { code }`: trajna neveljavnost overjanja ali kvote (npr. HTTP 401–403), trajno izolira to režo

### Prio, Phase a SlotSet

- `Prio`: stroga tristopenjska prioriteta čakalne vrste zahtev, in sicer po vrsti `Retry` (ponovni poskus), `Cont` (nadaljevanje v več krogih) in `New` (nove naloge)
- `Phase`: fáza zahltenia slotu, zahŕňa `Idle`, `Fast` (rýchly štart), `Probe`, `Cruise`, `Cool`, `Recover` a `Dead`
- `SlotSet`: kompaktna bitna slika rež, ki jih je posamezna zahteva že poskusila; pri `<= 64` režah je vse vgrajeno brez dodeljevanja na kopici

## Mechanizmus

- Rýchly štart poháňaný dátami: každý slot prejde z `Idle` do fázy `Fast` po odoslaní prvej požiadavky, začína od `1`, súčasne sa udržiava najviac `1` prebiehajúca požiadavka bez platných dát odozvy; až po prijatí prvých dát odozvy a uplynutí aspoň `probe_step` (predvolane `1` s, nastaviteľné na `0`) od posledného rozšírenia sa okno zvýši o `1` a prepustí sa ďalší súbežný tok, kým sa neprinikne prvé prepchanie alebo chyba
- Odchýlka ukotvená do aktívneho toku: akákoľvek prechodná chyba v fáze `Fast` alebo následné prepchanie okamžite ukončí rýchly štart a spustí odchýlku; chyby súbežných požiadaviek v tom istom generácii odpočítajú okno len raz, spodná hranica je ukotvená na počte aktívnych požiadaviek s prijatými dátami odozvy, čím sa predíde kaskádovému zúženiu okna
- Obnova jednorázovým prieskumom: po ukončení chladenia sa prejde do fázy `Recover`, kde sa prepustí iba `1` nepotvrdená požiadavka na overenie obnovy hore prúdom; po prijatí prvých dát odozvy sa prejde do `Cruise` a odomkne sa celé okno
- Tristopenjska čakalna vrsta O(1) in en časovnik: uporablja slab rež in en sam časovnik za prebujanje; ob preklicu ali poteku roka, ko se Future zavrže, se odstranitev izvede v O(1), brez puščanja v ozadju
