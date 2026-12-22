# auto_conc

Een aanpassende concurrente skeduleerder vir konkurrente roepings oor multipele koppelvlakke en multipele tokens, wat op die [hio](https://docs.rs/hio) enkelpiker asinchronese-runtime dra.

Die werklike tempo-beperking-drempels van bo-stream dienste verander dikwels dinamies met tyd en sleutelkwotas; 'n vaste konkerensie-aantal of verdoo deurvoer of herhaal tempo-beperking

`auto_conc` verken die konkerensie-boonsteperk onafhanklik vir elke slot beginnend by `1`, pas die venster glad aan op basis van eerste-byte-latensie-tendense en reaksie-uiteindes, en skakel en isoleer slots by tempo-beperking of permanente uitval

## Gebruik

Linux skakel `hio/uring` standaard aan. Nadat die toepassing ook `hio/epoll` aangeskakel het, sal dit tydens uitvoering outomaties na `epoll` terugval indien die kernel of houer `io_uring` deaktiveer. Wanneer slegs `epoll` gebruik word, moet die toepassing die standaardfunksies van hierdie biblioteek en `hio` uitskakel en `hio/epoll` aktiveer.

```rust
//! Awdaptiewe enkel-slot skedulering-demo: lease verkry, eerste-byte-duur verslaan, tempo-beperking-afkoeling hanteer en snaphot lees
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

  // Verkry die eerste beskikbare slot met New-prioriteit
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Rapporteer die eerst-byt-tydstelting dadelik wanneer die eerste geldige reaksiedata ontvang word
    lease.on_first_byte(Duration::from_millis(120));
    // Simuleer hierdie slot het 429 tempo-beperking getrigg en kry die afkoelingsadviesduur
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // Oorslaan by herhaling die afgetoekte slots en skeduleer onmiddellik na 'n ander gesonde slot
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

Voer die voorbeeld uit:

```bash
cargo run -p auto_conc --example sim
```

## Koppelvlak

### Hub

Multi-slot awdaptiewe konkerensie-skeduleringssentrum

- `Hub::new(slot_cnt, max_conc)`: Skep 'n skeduleerder met verstekparameters, die gespesifiseerde slot-aantal en die globale konkerensie-boonsteperk
- `Hub::with_cfg(slot_cnt, cfg)`: Gebruik 'n aangepaste `Cfg` om 'n skeduleerder te skep
- `acquire(prio, avoid)`: Versoek 'n beskikbare slot-lease volgens prioriteit, sla slots in `avoid` oor, en keur `Acquire` terug
- `snap()`: Keur 'n globale opgesomde snaphot `HubSnap` terug (huidige konkerensie, tans ingetree-strale, huidige venster en `cap`, historiese piek, waglyn-aantalle, lewende slots, opgehoopte tokens)
- `slot_snap(slot)`: Keur die `SlotSnap`-snaphot van die gespesifiseerde slot terug

### Cfg en DEFAULT_MAX

Skeduleerder-parameterinstellings:

- `DEFAULT_MAX`: Verstek globale konkerensie-boonsteperk `4096` (enkele slots begin steeds by `1` om te verken)
- `max_conc`: Globale konkerensie-totaal boonsteperk
- `probe_step`: Minimale vensteruitbreidingsinterval wanneer data bevestig en gesond is (standaard `1s`, stel op `0` vir suiwer eerst-byt-ankomste-gebaseerde uitbreiding)
- `base_cool` / `max_cool`: Tempo-beperking-afkoeling basis- en maksimum-duur (verstek `1s` tot `30s`)
- `pace_gap`: Minimum interval tussen opeenvolgende versendinge op dieselfde slot (verstek `25ms`)

### Acquire en Lease

- `Acquire::Lease(lease)`: Verkregte slot-verhuur; `slot()` gee die slot-indeks terug, `on_first_byte(ttft)` verfris die veragtings-baseline en ontsluit vinnige-opstart-uitbreiding wanneer die eerste reaksiedata ontvang word, `settle(outcome)` reken hierdie aanvraag af en gee 'n koelaf-melding terug
- `Acquire::Exhausted`: Daar is steeds lewende slots, maar almal word deur `avoid` gedek
- `Acquire::AllDead`: Alle slots is permanent gedeaktiveer (of slot-aantal is `0`)

'n `Lease` wat weggegooi word voordat `settle` aangeroep is, gee outomaties die kwotasie terug as `Outcome::Abort`

### Outcome

Versoek-afsluiting-terugvoer:

- `Outcome::Ok { tok }`: Versoek suksesvol en ophoop token-aantalle
- `Outcome::Congest { severity, retry_after, tok }`: Tempo-beperking, oorlading of netwerkeiwings, aktiveer vensterterugtrek en afkoeling
- `Outcome::Abort`: Plaatslike kansellasie of nie-besig mislukking, slegs slot teruggegee sonder vensterinkromping
- `Outcome::Dead { code }`: Outentikasie of kwotasie permanent ongeldig (bv. HTTP 401–403), isoleer die slot permanent

### Prio, Phase en SlotSet

- `Prio`: Driede-uit strikte prioriteite vir die versoek-waglyn, naamlik `Retry` (herhaling), `Cont` (meerdere-rondes hervatting) en `New` (nuwe taak)
- `Phase`: die slot-kongestiefase, insluitend `Idle`, `Fast` (vinnige begin), `Probe`, `Cruise`, `Cool`, `Recover` en `Dead`
- `SlotSet`: 'n Kompakte bitkaart wat slots wat reeds vir 'n enkele versoek probeer is, opneem; `<= 64` slots is heeltemal inlyn sonder stooiallokasie

## Meganisme

- Data-gestuurde vinnige opstart: Elke slot tree in die `Fast` fase in nadat dit sy eerste aanvraag vanuit `Idle` gestuur het, begin by `1`, met ten hoogste `1` onbevestigde in-vlug-aanvraag gelyktydig; voeg `1` by en laat die volgende parallelle vry slegs wanneer die eerste reaksiedata ontvang is en ten minste `probe_step` (standaard `1` sekondes, kan op `0` gestel word) verby is sedert die laaste uitbreiding, tot die eerste congestie of fout voorkom
- In-stroom verankerde terugtrek: Enige oombliklike fout of opevolgende congestie tydens die `Fast` fase beëindig onmiddellik die vinnige opstart en trek terug; parallelle foute in dieselfde generasie trek slegs een keer die venster af, die ondergrens is veranker aan die aantal in-stroom-aanvrage wat reeds eerst-byt-data ontvang het, om kettingreaksie-vensterkrimpings te voorkom
- Enkelskoot-proefbalk-herstel: Na die koelperiode se einde tree in die `Recover` fase in, laat slegs `1` onbevestigde aanvraag vry om bostroomherstel te verifieer, en tree eers na `Cruise` oor om die volledige venster te ontsluit nadat die eerste reaksiedata ontvang is
- Driede-uit O(1) wagtalle en enkeltimer: Gebruik 'n slot-slab en 'n enkele timer-wekker; by taak-kansellasie of tyd-uit Future-diskwalifisering is O(1) uitskifting, sonder agtergrond-lek
