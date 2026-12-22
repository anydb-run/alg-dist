# auto_conc

En adaptiv scheduler til samtidige kald med flere grænseflader og flere tokens, der kører på [hio](https://docs.rs/hio), en asynkron single-core-runtime.

De faktiske rate-limit-tærskler hos upstream-tjenester ændrer sig ofte dynamisk over tid og i forhold til nøglekvo ter; et fast concurrencyniveau spilder enten gennemstrømning eller udløser gentagne rate-limits.

`auto_conc` undersøger uafhængigt den maksimale concurrency for hver slot fra `1` og justerer vinduen glidende baseret på trenden i first-byte-latens og responsresultater samt skifter og isolerer slots ved rate-limiting eller permanent ude af drift.

## Brug

Linux har `hio/uring` aktiveret som standard. Hvis applikationen også aktiverer `hio/epoll`, vil runtime automatisk falde tilbage til `epoll`, hvis kerne eller container deaktiverer `io_uring`. Ved udelukkende brug af `epoll` skal applikationen deaktivere standardfunktionerne i dette bibliotek og `hio`, og aktivere `hio/epoll`.

```rust
//! Demonstrering af adaptiv enkeltslotskaler: anskaffelse af lease, rapportering af first-byte-latens, håndtering af rate-limit-cooldown og læsning af snapshot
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

  // Anskaff den første tilgængelige slot med New-prioritet
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Rapportér omgående tid til første byte, når første gyldige responsdata er modtaget
    lease.on_first_byte(Duration::from_millis(120));
    // Simulér at slot udløser 429 rate-limit og få den anbefalede cooldown-varighed
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // Ved gentagelse springer over afkølede slots og planlægger omgående til en anden sund slot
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

Kør eksemplet:

```bash
cargo run -p auto_conc --example sim
```

## Interface

### Hub

Multislots adaptiv concurrencysskalerhub.

- `Hub::new(slot_cnt, max_conc)`: Opret skaleren med standardparametre, angivet antallet af slots og global concurrencyøvregrænse
- `Hub::with_cfg(slot_cnt, cfg)`: Opret skaleren med en tilpasset `Cfg`
- `acquire(prio, avoid)`: Anskaff lease for en tilgængelig slot efter prioritet, spring slots i `avoid` over og returnerer `Acquire`
- `snap()`: Returnerer et globalt opsummeret snapshot `HubSnap` (aktuel concurrency, antal aktive in-flight anmodninger, aktuel vindue og `cap`, historisk peak, køstørrelse, antal levende slots, kumuleret tokental)
- `slot_snap(slot)`: Returnerer `SlotSnap`-snapshot for den angivne slot

### Cfg og DEFAULT_MAX

Skalerens parameterkonfiguration:

- `DEFAULT_MAX`: Standard global concurrencyøvregrænse `4096` (enkelte slots starter stadig med at undersøge fra `1`)
- `max_conc`: Global samlet concurrencyøvregrænse
- `probe_step`: Minimum interval for vindueudvidelse, når data er bekræftet og sundt (standard `1s`, sæt til `0` for udelukkende at udvide efter ankomsttempo for første byte)
- `base_cool` / `max_cool`: Basis- og maksimal varighed for rate-limit-cooldown (standard `1s` til `30s`)
- `pace_gap`: Minimalt interval mellem på hinanden følgende afsendelser på samme slot (standard `25ms`)

### Acquire og Lease

- `Acquire::Lease(lease)`: Det erhvervede slotleje; `slot()` returnerer slotindeks, `on_first_byte(ttft)` forfrisker latensbaseline og låser op for hurtigstart-vindueudvidelse ved modtagelse af første responsdata, `settle(outcome)` afslutter denne forespørgsel og returnerer en kølevarsling
- `Acquire::Exhausted`: Der findes levende slots, men de er alle dækket af `avoid`
- `Acquire::AllDead`: Alle slots er permanent deaktiveret (eller slotantal er `0`)

En `Lease`, der kasseres før `settle` kaldes, returnerer automatisk kvoten som `Outcome::Abort`.

### Outcome

Anmodningsafslutningsfeedback:

- `Outcome::Ok { tok }`: Anmodning lykkedes, tokental kumuleret
- `Outcome::Congest { severity, retry_after, tok }`: Rate-limit, overbelastning eller netværksforstyrrelse, udløser vinduesrollback og cooldown
- `Outcome::Abort`: Lokalt afbrud eller ikke-kongestionsfejl, returnerer kun slot uden at reducere vinduet
- `Outcome::Dead { code }`: Autorisation eller kvote permanent udløbet (f.eks. HTTP 401–403), isolerer sloten permanent

### Prio, Phase og SlotSet

- `Prio`: Tre-niveau streng prioritet for anmodningskøen i rækkefølge: `Retry` (gentag), `Cont` (fortsætning over flere runder) og `New` (ny opgave)
- `Phase`:Slot-overbelastningsfase, omfatter `Idle`, `Fast` (hurtig start), `Probe`, `Cruise`, `Cool`, `Recover` og `Dead`
- `SlotSet`: Kompakt bitmap, der registrerer slots prøvet ved en enkelt anmodning; `<= 64` slots er fuldt inline uden heapallokering

## Mekanisme

- Datastyret hurtigstart: Hver slot går fra `Idle` til `Fast`-fasen efter at have afsendt første forespørgsel, startende fra `1`, med højst `1` in-flight-forespørgsel uden gyldigt data; først når første responsdata er modtaget og mindst `probe_step` (standard `1` sek., kan sættes til `0`) er forløbet siden seneste udvidelse, inkrementeres vinduet med `1`, og næste samtidighed frigives, indtil første tilstopning eller fejl opstår
- Forankret backoff for in-flight-forespørgsler: Enhver midlertidig fejl eller efterfølgende tilstopning i `Fast`-fasen terminerer hurtigstarten med det samme og udløser backoff; samtidige fejl i samme generation trækker vinduet ned med én, gulvet forankres til antallet af in-flight-forespørgsler, der har modtaget første responsdata, for at undgå kaskadevinduemindskæringer
- Enkeltprobe-gendannelse: Efter køleperioden afsluttes, skiftes til `Recover`-fasen, hvor kun `1` ubekræftet forespørgsel frigives for at verificere opstrøms-genoprettelse; efter modtagelse af første responsdata skiftes til `Cruise` for at låse op for hele vinduet
- Tre-niveaus O(1)-kø med en enkelt timer: Brug slot-slab og en enkelt scheduled wake-up; O(1)-fjernelse ved opgaveafbrud eller timeout der kasserer Future uden baggrunds-lækage
