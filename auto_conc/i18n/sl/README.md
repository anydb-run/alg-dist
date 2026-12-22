# auto_conc

Adaptivni konkurenčni razporejevalnik za hkratne klice prek več vmesnikov in več žetonov, ki deluje na enojedrskem asinhronem okolju za izvajanje [hio](https://docs.rs/hio).

Praga omejevanja hitrosti zgornjih storitev pogosto dinamično spreminjajo s časom in kvotami ključev; fiksno število konkurenčnosti bodisi zapravlja prenosno sposobnost, bodisto ponovno sproži omejevanje hitrosti.

`auto_conc` za vsako leže samostojno raziskuje zgornjo mejo konkurenčnosti od `1` dalje, gladko prilagaja okno na podlagi trendov latentnosti prvega bajta in rezultatov odzivov ter preklopi in loči leže ob omejevanju hitrosti ali trajni okvare.

## Uporaba

Linux privzeto omogoča `hio/uring`. Ko aplikacija hkrati omogoči `hio/epoll`, se bo ob onemogočeni funkciji `io_uring` v jedru ali vsebniku med izvajanjem samodejno vrnila na `epoll`. Če se uporablja samo `epoll`, mora aplikacija onemogočiti privzete funkcije te knjižnice in `hio` ter omogočiti `hio/epoll`.

```rust
//! Demonstracija prilagodljivega enoležnega razvrščanja: pridobitev najema, poročanje o latentnosti prvega bajta, obravnava ohlajanja omejevanja in branje snapshota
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

  // S prednostjo New zahtevamo prvo razpoložljivo leže
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Ob prejemu prvih veljavnih podatkov odziva takoj poročaj o zamudi do prvega bajta
    lease.on_first_byte(Duration::from_millis(120));
    // Simuliramo sprožitev omejevanja 429 na leže in pridobimo predlagano trajanje ohlajanja
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // Ob ponovni poskusu preskočimo ohlajene leže in takoj razvrstimo na drugo zdrav leže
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

Zagon primera:

```bash
cargo run -p auto_conc --example sim
```

## Vmesnik

### Hub

Prilagodljivi večleži konkurenčni razvrstovalni center.

- `Hub::new(slot_cnt, max_conc)`: Ustvari razvrstovalnik s privzetimi parametri, določenim številom ležišč in globalno zgornjo mejo konkurenčnosti
- `Hub::with_cfg(slot_cnt, cfg)`: Ustvari razvrstovalnik s prilagojeno `Cfg`
- `acquire(prio, avoid)`: Po prednostnem vrstnem redu zahteva najem razpoložljive leže, preskoči ležišča v `avoid`, vrne `Acquire`
- `snap()`: Vrne globalni povzetek `HubSnap` (trenutna konkurenčnost, število vstopajočih tokov, trenutno okno in `cap`, zgodovinski vrh, število v čakalni vrsti, število živih ležišč, skupno število žetonov)
- `slot_snap(slot)`: Vrne snapshot `SlotSnap` za določeno leže

### Cfg in DEFAULT_MAX

Konfiguracijski parametri razvrstovalnika:

- `DEFAULT_MAX`: Privzeta globalna zgornja meja konkurenčnosti `4096` (posamezna leže se začne z raziskovanjem od `1`)
- `max_conc`: Skupna globalna zgornja meja konkurenčnosti
- `probe_step`: Najmanjši presledek za širjenje okna, ko so podatki potrjeni in stanje zdravo (privzeto `1s`; ob nastavitvi `0` se okno širi izključno po ritmu prihoda prvega bajta)
- `base_cool` / `max_cool`: Osnovno in zgornje trajanje ohlajanja omejevanja (privzeto `1s` do `30s`)
- `pace_gap`: Najmanjši razmik med zaporednimi pošiljkami na isti leži (privzeto `25ms`)

### Acquire in Lease

- `Acquire::Lease(lease)`: pridobljena najemna pravica za predal; `slot()` vrne indeks predala, `on_first_byte(ttft)` ob prejemih prvih podatkov odziva osveži zamudno osnovo in odkleje širjenje okna hitrega zagona, `settle(outcome)` zaključi to zahtevo in vrne opozorilo o ohlajanju
- `Acquire::Exhausted`: Še obstajajo živa ležišča, a so vsa pokrita v `avoid`
- `Acquire::AllDead`: Vsa ležišča so trajno onemogočena (ali je število ležišč `0`)

`Lease` ob zavrnitvi pred klicem `settle` samodejno vrne kvoto kot `Outcome::Abort`.

### Outcome

Povratna informacija o poravnavi zahtev:

- `Outcome::Ok { tok }`: Uspešna zahteva s kumulativnim številom žetonov
- `Outcome::Congest { severity, retry_after, tok }`: Omejevanje hitrosti, preobremenitev ali omrežno nihanje, sproži nazajvlek okna in ohlajanje
- `Outcome::Abort`: Lokale prekinitev ali neobremenitvena odpoved, vrne le leže brez skrčenja okna
- `Outcome::Dead { code }`: Trajno neveljaven avtentifikacijski ali kvotni ključ (npr. HTTP 401–403), trajno loči leže

### Prio, Phase in SlotSet

- `Prio`: Trije strogo prednostni nivoji vrstice zahtev, v vrstnem redu `Retry` (ponovitev), `Cont` (večkratna nadaljevanja) in `New` (nova naloga)
- `Phase`: faza congestije slota, vključno s `Idle`, `Fast` (hitel zagon), `Probe`, `Cruise`, `Cool`, `Recover` in `Dead`
- `SlotSet`: Kompaktna bitovna zanka, ki beleži ležišča, že poskusena v eni zahtevi; do `64` ležišč celostno vgrajenih brez dodelitve sklada

## Mehanizem

- Podatkovno vodeno hitro zagon: Vsak predal po pošiljanju prve zahteve iz `Idle` preide v fazo `Fast`, ki se začne pri `1` in hkrati ohranja največ `1` zahtevo v teku, ki še ni prejela veljavnih podatkov; šele ko prejememo prve podatke odziva in od zadnjega širjenja okna je minilo vsaj `probe_step` (privzeto `1` s, nastavljivo na `0`), se okno poveča za `1` in se pusti, da potuje naslednja vzporedna zahteva, dokler se ne pojavi prva natrpanost ali napaka
- Povratno umikanje, sidrano na zahteve v teku: Kakršnakoli prehodna napaka v fazi `Fast` ali naknadna natrpanost takoj prekineta hiter zagon in sproži povratno umikanje; vzporedni napaki v isti generaciji zmanjšajo okno le enkrat, spodnja meja pa je sidrana na število zahtev v teku, ki so že prejеле prve podatke odziva, da preprečimo kaskadno zmanjševanje okna
- Obnova z enostranskim preizkusem: Po koncu ohlajanja se preide v fazo `Recover`, kjer se pusti, da potuje le `1` nepotrjena zahteva za preverjanje obnove zgornjega strežnika; po prejemih prv
- Trije O(1) vrstni in eni časovni števnik: Uporablja slab ležišč in enega časovnega zbudilnika; pri prekinjanju ali prekoračitvi časa naloge se Future odstrani v O(1), brez ozadnih puščanja
