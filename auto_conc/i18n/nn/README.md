# auto_conc

Eit adaptivt samtydsskedar for konkurrale aufråing på fleire grensesnitt med fleire token, kjører på den enkelkjerneasynkrona kjørertida til [hio](https://docs.rs/hio).

Dei reelle grensene for trafikkavgrensing i oppstraumsstenester endrar seg ofte dynamisk med tid og nøkkelkvote; fast samtidigheit vil anten kaste bort gjennomstrøyming eller utløyse trafikkavgrensing om og om att.

`auto_conc` sonderer den øvre samtidigheitsgrensa uavhengig frå `1` for kvart spor, jamnar vindauget etter utviklinga i tid til første byte og svarresultat, og byter og isolerer spor ved trafikkavgrensing eller permanent ugyldigheit.

## Bruk

Linux aktiverer `hio/uring` som standard. Når ei applikasjon òg aktiverer `hio/epoll`, vil han automatisk falle tilbake til `epoll` under køyring dersom kjernen eller containeren deaktiverer `io_uring`. Når ein berre nyttar `epoll`, må applikasjonen slå av standardfunksjonane i dette biblioteket og `hio`, og aktivere `hio/epoll`.

```rust
//! Demonstrasjon av adaptiv skedulering for eitt spor: hent leige, rapporter tid til første byte, handter avkjøling ved trafikkavgrensing og les snapshot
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

  // Søk om første ledige spor med prioritet New
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Meld om tilgangstid for første byte (TTFB) i tide når første gyldige responsdata er motteken
    lease.on_first_byte(Duration::from_millis(120));
    // Simuler at sporet utløyser 429-trafikkavgrensing og hent tilrådd avkjølingstid
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // Hopp over avkjølte spor ved nytt forsøk og skeduler straks til eit anna friskt spor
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

Køyr eksempel:

```bash
cargo run -p auto_conc --example sim
```

## Grensesnitt

### Hub

Sentral for adaptiv samtidigheitsskedulering med fleire spor.

- `Hub::new(slot_cnt, max_conc)`: opprettar ein skedulerar med standardparametrar, gjeve tal på spor og global øvre samtidigheitsgrense
- `Hub::with_cfg(slot_cnt, cfg)`: opprettar ein skedulerar med ein eigen `Cfg`
- `acquire(prio, avoid)`: søkjer om leige for eit ledig spor etter prioritet, hoppar over spor i `avoid` og returnerer `Acquire`
- `snap()`: returnerer eit globalt oppsummeringssnapshot `HubSnap` (gjeldande samtidigheit, tal på straumar som er komne inn, gjeldande vindauge og `cap`, historisk topp, tal i kø, tal på levande spor, akkumulert tal på token)
- `slot_snap(slot)`: returnerer eit `SlotSnap`-snapshot for det angjeve sporet

### Cfg og DEFAULT_MAX

Parameterkonfigurasjon for skeduleraren:

- `DEFAULT_MAX`: standard global øvre samtidigheitsgrense `4096` (eit enkelt spor byrjar framleis sonderinga frå `1`)
- `max_conc`: global total øvre samtidigheitsgrense
- `probe_step`: Minste intervall for utviding av vindauget når data er bekrefta og frisk (standard `1s`, set til `0` for rein utviding basert på ankomsttempo for første byte)
- `base_cool` / `max_cool`: grunn- og makstid for avkjøling ved trafikkavgrensing (standard `1s` til `30s`)
- `pace_gap`: minste avstand mellom påfølgjande sendingar på same spor (standard `25ms`)

### Acquire og Lease

- `Acquire::Lease(lease)`: Leie for oppnått slott; `slot()` returnerar slottsindeksen, `on_first_byte(ttft)` oppdaterar latensbaselinjen og løyser opp hurtigstart-utviding når første responsdata er motteken, `settle(outcome)` avsluttar denne forespurnaden og gjev tilbakemelding om kjøleperiode
- `Acquire::Exhausted`: det finst framleis levande spor, men alle er dekte av `avoid`
- `Acquire::AllDead`: alle spor er permanente deaktiverte (eller talet på spor er `0`)

`Lease` som blir kasta før `settle` er kalla, returnerer automatisk kvoten som `Outcome::Abort`.

### Outcome

Tilbakemelding frå avrekning av førespurnad:

- `Outcome::Ok { tok }`: førespurnaden lukkast og talet på token blir akkumulert
- `Outcome::Congest { severity, retry_after, tok }`: trafikkavgrensing, overbelastning eller nettverksjitter, som utløyser tilbakerulling av vindauget og avkjøling
- `Outcome::Abort`: lokal avbryting eller feil som ikkje skuldast overbelastning; returnerer berre sporet utan å krympe vindauget
- `Outcome::Dead { code }`: autentisering eller kvote er permanent ugyldig (t.d. HTTP 401–403), og sporet blir permanent isolert

### Prio, Phase og SlotSet

- `Prio`: tre nivå av streng prioritet i førespurnadskøen, i rekkjefølgje `Retry` (nytt forsøk), `Cont` (halde fram over fleire rundar) og `New` (ny oppgåve)
- `Phase`: slot-trengselsfase, som omfattar `Idle`, `Fast` (rask oppstart), `Probe`, `Cruise`, `Cool`, `Recover` og `Dead`
- `SlotSet`: eit kompakt bitkart som registrerer spor som er prøvde i ein enkelt førespurnad; `<= 64` spor er heilt inlinja utan haugallokering

## Mekanisme

- Datastyrt hurtigstart: Kvart slott sender første forespurning frå `Idle` og går inn i `Fast`-fasen, startar frå `1`, og har maks `1` inngåande forespurning utan mottat gyldig data; berre når første responsdata er motteken og minst `probe_step` (standard `1` sekund, kan set
- Strømfestet backoff: Ved noko midlertidig feil i `Fast`-fasen eller etterfølgjande kongestjon, stopp hurtigstarten umiddelbart og back off; samtidige feil i same generasjon reduserer vindauet berre éin gong, nedre grense er festa til talet på aktive strømforgjerder som har mottatt første svardata, for å unngå kjedeviksnande vindaukrymping
- Enkelprobe-gjenoppretting: Når køleperioden er over, går ein over til `Recover`-fasen og slepp berre éi ubekrefta forespurnad gjennom for å verifisere oppstrøms gjenoppretting; først ved mottak av første svardata går ein over til `Cruise` og låsar opp heile vindauet
- Tre-nivå O(1)-kø og ein enkelt timer: brukar spor-slab og ein enkelt timer-vekkjar; når ein oppgåve blir avbroten eller ein Future blir kasta ved timeout, blir han fjerna i O(1) utan bakgrunnslekkasje
