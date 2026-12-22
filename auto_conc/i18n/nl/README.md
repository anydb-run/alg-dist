# auto_conc

Een adaptieve concurrente scheduler voor gelijktijdige aanroepen met meerdere interfaces en tokens, draaiend op de single-core asynchrone runtime van [hio](https://docs.rs/hio).

De echte rate-limitdrempels van upstreamservices veranderen vaak dynamisch in de loop van de tijd en per sleutelquota; een vast concurrentieniveau leidt dan tot verspilling van throughput of herhaaldelijk activeren van rate limits

`auto_conc` detecteert voor elk slot onafhankelijk de concurrentiegrens uitgaande van `1`, past het venster soepel aan op basis van de eerste-byte-latentietrend en responsresultaten, en schakelt of isoleert slots bij rate limiting of permanente uitval

## Gebruik

Linux schakelt standaard `hio/uring` in. Nadat een applicatie tegelijkertijd `hio/epoll` heeft ingeschakeld, wordt bij het uitschakelen van `io_uring` door de kernel of container automatisch overgeschakeld naar `epoll` tijdens de runtime. Wanneer alleen `epoll` wordt gebruikt, moet de applicatie de standaardfuncties van deze bibliotheek en `hio` uitschakelen en `hio/epoll` inschakelen.

```rust
//! Adaptieve single-slot scheduling demo: lease ophalen, eerste-byte-tijd rapporteren, rate-limit-cooldown verwerken en snapshot lezen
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

  // Vraag de eerst beschikbare slot aan met New-prioriteit
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Rapporteer de time-to-first-byte (TTFB) zo snel mogelijk bij ontvangst van de eerste geldige responsdata
    lease.on_first_byte(Duration::from_millis(120));
    // Simuleer dat deze slot een 429 rate limit heeft getriggert en de aanbevolen cooldown-duur ophaalt
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // Bij herhaalde pogingen gekoelde slots overslaan en direct plannen op een andere gezonde slot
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

Voorbeeld uitvoeren:

```bash
cargo run -p auto_conc --example sim
```

## Interface

### Hub

Adaptief multi-slot concurrentie-schedulingcentrum

- `Hub::new(slot_cnt, max_conc)`: scheduler aanmaken met standaardparameters, opgegeven aantal slots en globale concurrentiegrens
- `Hub::with_cfg(slot_cnt, cfg)`: scheduler aanmaken met een aangepaste `Cfg`
- `acquire(prio, avoid)`: beschikbaar slotlease aanvragen op basis van prioriteit, slots in `avoid` overslaan, `Acquire` retourneren
- `snap()`: globale samenvatting-snapshot `HubSnap` retourneren (huidige concurrentie, aantal actieve stromen, huidig venster en `cap`, historische piek, wachtrijlengte, levende slots, totaal aantal tokens)
- `slot_snap(slot)`: `SlotSnap`-snapshot van het opgegeven slot retourneren

### Cfg en DEFAULT_MAX

Schedulerparameterrconfiguratie:

- `DEFAULT_MAX`: standaard globale concurrentiegrens `4096` (een enkel slot begint nog steeds bij `1` voor detectie)
- `max_conc`: globale totale concurrentiegrens
- `probe_step`: het minimale interval voor vensteruitbreiding zodra de data bevestigd is en de status gezond (standaard `1s`; op `0` ingesteld wordt uitsluitend het tempo van de first-byte-ontvangst als basis voor vensteruitbreiding gehanteerd)
- `base_cool` / `max_cool`: basis- en maximale cooldown-duur bij rate limiting (standaard `1s` tot `30s`)
- `pace_gap`: minimale interval tussen opeenvolgende verzendingen op dezelfde slot (standaard `25ms`)

### Acquire en Lease

- `Acquire::Lease(lease)`: de verkregen slotverhuur; `slot()` geeft de slot-index terug, `on_first_byte(ttft)` bijwerkt de latentie-baseline en ontgrendelt de fast-start-vensteruitbreiding bij ontvangst van de eerste responsdata, `settle(outcome)` verwerkt de huidige aanvraag en retourneert een afkoelingsindicator
- `Acquire::Exhausted`: er zijn nog levende slots, maar ze worden allemaal gedekt door `avoid`
- `Acquire::AllDead`: alle slots zijn permanent uitgeschakeld (of het slot-aantal is `0`)

Een `Lease` die wordt verworpen zonder `settle` te hebben aangeroepen, geeft automatisch quota terug als `Outcome::Abort`

### Outcome

Verzoekregistratie-feedback:

- `Outcome::Ok { tok }`: aanvraag geslaagd en token-aantal bijgehouden
- `Outcome::Congest { severity, retry_after, tok }`: rate limiting, overbelasting of netwerkfluctuatie; activeert vensterterugval en cooldown
- `Outcome::Abort`: lokale annulering of niet-congestieve mislukking; alleen slot teruggeven zonder venster te verkleinen
- `Outcome::Dead { code }`: permanente ongeldigheid van authenticatie of quota (bijv. HTTP 401–403); de slot wordt permanent geïsoleerd

### Prio, Phase en SlotSet

- `Prio`: strikte drie-niveaus prioriteit voor de aanvraagwachtrij, volgorde: `Retry` (herhaalpoging), `Cont` (meervoudige voortzetting) en `New` (nieuwe taak)
- `Phase`: de fase van slotverstopping, waaronder `Idle`, `Fast` (snel opstarten), `Probe`, `Cruise`, `Cool`, `Recover` en `Dead`
- `SlotSet`: compacte bitmap die de slots registreert die al in een enkele aanvraag zijn geprobeerd; `<= 64` slots volledig inline zonder heap-allocatie

## Mechanisme

- Data-gedreven fast-start: na het versturen van de eerste aanvraag vanuit `Idle` schakelt elk slot over naar de `Fast`-fase, begint bij `1` en houdt tegelijkertijd maximaal `1` in-vlucht-aanvraag vast die nog geen geldige data heeft ontvangen; pas na ontvangst van de eerste responsdata én wanneer de vorige vensteruitbreiding minstens `probe_step` (standaard `1` seconde, instelbaar op `0`) geleden is, wordt `1` opgeteld en de volgende concurrentie toegelaten, totdat voor het eerst congestie of een fout optreedt
- In-vlucht-geancreerde backoff: in de `Fast`-fase beëindigt elke transiënte fout of nadien optredende congestie de fast-start onmiddellijk en wordt backoff toegepast; gelijktijdige fouten binnen dezelfde generatie verminderen het venster slechts één keer, met als ondergrens het aantal in-vlucht-aanvragen die al eerste responsdata hebben ontvangen, om een cascaderende vensterkrimp te voorkomen
- Enkele probe-herstel: na afloop van de afkoelingsperiode wordt de `Recover`-fase ingegaan, waarbij slechts `1` onbevestigde aanvraag wordt toegelaten om herstel upstream te verifiëren; na ontvangst van de eerste responsdata wordt overgeschakeld naar `Cruise` en het volledige venster ontgrendeld
- Drie-niveaus O(1) wachtrij met één timer: gebruik van een slot-slab en een enkele timerwaker; bij annulering of time-out van een taak wordt de Future in O(1) verwijderd, zonder achtergrondlekken
