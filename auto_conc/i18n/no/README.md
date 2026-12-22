# auto_conc

Ett adaptivt parallellscheduler for parallele kall med flere grensesnitt og flere tokens, kjørt på den enkeltkjernede asynkrone runtimen til [hio](https://docs.rs/hio).

De faktiske hastighetsbegrensningstersklene hos oppstrøms tjenester endres ofte dynamisk med tid og nøkkelkvoter. En fast konkurrensgrad sløser enten med gjennomsnittlig båndbredde eller utløser gjentatte ganger hastighetsbegrensningen.

`auto_conc` undersøker uavhengig for hver spalt fra `1` opp til maksimumskonkurrens, justerer vindingen jevnt basert på trenden i varighet til første byte og responsresultater, og bytter ut eller isolerer spalter ved hastighetsbegrensning eller permanent feil.

## Bruk

Linux aktiverer `hio/uring` som standard. Når en applikasjon samtidig aktiverer `hio/epoll`, vil den automatisk falle tilbake til `epoll` under kjøring dersom kjernen eller containeren deaktiverer `io_uring`. Når bare `epoll` brukes, må applikasjonen deaktivere standardfunksjonene i dette biblioteket og `hio`, samt aktivere `hio/epoll`.

```rust
//! Demo av adaptiv enkeltspalt-oppsett: anskaff leie, rapportér varighet til første byte, håndter avkjøling ved hastighetsbegrensning og lese snottskudd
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

  // Anskaff den første ledige spalten med New-prioritet
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Rapporter forsinkelsen til første byte så snart første gyldige responsdata er mottatt
    lease.on_first_byte(Duration::from_millis(120));
    // Simulér at spalten utløser 429-hastighetsbegrensning og hent anbefalt avkjølingstid
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // Ved nyforsøk hopp over avkjølt spalter og planlegg umiddelbart til en annen frisk spalt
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

Kjør eksemplet:

```bash
cargo run -p auto_conc --example sim
```

## Grensesnitt

### Hub

Menspalt adaptiv konkurrensskaleringssenter.

- `Hub::new(slot_cnt, max_conc)`: Oppretter skaler med standardparametre, angitt antall spalter og global maksimumskonkurrens
- `Hub::with_cfg(slot_cnt, cfg)`: Oppretter skaler med tilpasset `Cfg`
- `acquire(prio, avoid)`: Anskaffer leie på ledig spalt etter prioritetsgrad, hoppover spalter i `avoid`, returnerer `Acquire`
- `snap()`: Returnerer globalt snottskudd `HubSnap` (gjeldende konkurrens, antall inngående strømmer, gjeldende vindu og `cap`, historisk topp, antall i kø, antall levende spalter, samlet antall tokens)
- `slot_snap(slot)`: Returnerer `SlotSnap`-snottskudd for angitt spalt

### Cfg og DEFAULT_MAX

Skalerparameterinnstillinger:

- `DEFAULT_MAX`: Standard global maksimumskonkurrens `4096` (enkeltspalt starter fortsatt med å undersøke fra `1`)
- `max_conc`: Global total maksimumskonkurrens
- `probe_step`: Minste intervall for vindusutvidring når data er bekreftet og sunnheten er god (standard `1s`; ved `0` utvides vinduet rent etter ankomsttempoet for første byte)
- `base_cool` / `max_cool`: Basis- og maksimumstid for avkjøling ved hastighetsbegrensning (standard `1s` til `30s`)
- `pace_gap`: Minste mellomrom mellom påfølgende pakker på samme spalt (standard `25ms`)

### Acquire og Lease

- `Acquire::Lease(lease)`: Oppnått slot-lease; `slot()` returnerer slot-indeksen, `on_first_byte(ttft)` oppdaterer forsinkelserbaslinjen og låser opp hurtigoppstartsvindusutvidring når første responsdata mottas, `settle(outcome)` ferdigstiller denne forespørselen og returnerer en kjøleavstandshinvisning
- `Acquire::Exhausted`: Det finnes levende spalter, men alle er dekket av `avoid`
- `Acquire::AllDead`: Alle spalter er permanent deaktivert (eller antall spalter er `0`)

Når `Lease` kastes før `settle` blir kalt, returneres kvoten automatisk som `Outcome::Abort`.

### Outcome

Forespørselavsluttningsfeedback:

- `Outcome::Ok { tok }`: Forespørsel gjennomført og tokensamletall oppdateres
- `Outcome::Congest { severity, retry_after, tok }`: Hastighetsbegrensning, overlast eller nettverksstøy, utløser vindingstillbakeføring og avkjøling
- `Outcome::Abort`: Lokal avbrytelse eller ikke-kongestjonom feil, returnerer bare spalten uten å trekke vindingen
- `Outcome::Dead { code }`: Godkjennelse eller kvote er permanent ugyldig (f.eks. HTTP 401–403), isolerer spalten permanent

### Prio, Phase og SlotSet

- `Prio`: Tre strengt prioritetsnivå i forespørskøen, i rekkefølge `Retry` (nyforsøk), `Cont` (flerrunderfortsettelse) og `New` (ny oppgave)
- `Phase`: fasen for overbelastning av slotten, inkludert `Idle`, `Fast` (hurtigstart), `Probe`, `Cruise`, `Cool`, `Recover` og `Dead`
- `SlotSet`: Kompakt bitmønster som registrerer spalter prøvd for en enkelt forespørsel; `<= 64` spalter er fullt innlinjet uten stakkallokasjon

## Mekanisme

- Datastyrt hurtigoppstart: Hver slot går fra `Idle` inn i `Fast`-fasen etter at den første forespørselen er sendt, starter vindusstørrelsen fra `1` og beholder samtidig i det maksimale `1` ubekreftet forespørsel i gang som ikke har mottatt gyldig data; først når første responsdata er mottatt og det har gått minst `probe_step` (standard `1` sekund, kan settes til `0`) siden sist vindusutvidring, økes vinduet med `1` og neste parallelle tillates, inntil den første tetsningen eller feilen oppstår
- Strømforankret backoff: I `Fast`-fasen avbrytes hurtigoppstarten og backoff iverksettes umiddelbart ved enhver transient feil eller ved senere tetsning; parallelle feilmeldinger i samme generasjon trekkes kun fra vinduet én gang, nedre grensen er forankret til antallet forespørsler i gang som allerede har mottatt første responsdata, for å unngå kaskadeforsverring av vindusminderung
- Enkeltprobe-gjenoppretting: Etter kjøleperioden går man inn i `Recover`-fasen, der kun `1` ubekreftet forespørsel tillates for å verifisere oppstrømsgjenoppretting; etter at første responsdata er mottatt, overføres man til `Cruise` og hever all vindusbegrensing
- Tre O(1)-køer og én tidsstyrer: Bruker spalt-slabb og én tidsbaseret vekker; O(1)-fjerning ved oppsigelse eller timeout som kaster Future, ingen bakgrunnslekasje
