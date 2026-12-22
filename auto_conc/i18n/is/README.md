# auto_conc

Sjálfstillandi samhliða skipuleggjandi fyrir samhliða köll á mörgum tærum og mörgum leturgerðum, keyrt á einbyrðan asynkrónan keyrslutíma [hio](https://docs.rs/hio).

Raunverulegar straumtakmörkunarmörk upstream þjónustu breyta oft dynamískt eftir tíma og lyklakvóta; fastur samhliðufjöldi annaðhvort eyðir framleiðni eða hvætir aftur og aftur straumtakmörkun.

`auto_conc` rannsakar samhliðamörk óháðum fyrir hvert hólf frá `1`, stillir glugga slétt miðað við seinkaáferð fyrsta stafs og svarúrnið, og skiptir og einangrar hólfið við straumtakmörkun eða varanlega óhefð.

## Notkun

Linux virkjar `hio/uring` sjálfgefið. Eftir að forrit virkjar jafnframt `hio/epoll` mun það á keyrslutíma sjálfkrafa falla til baka í `epoll` ef kjarninn eða ílátin hafa slökkt á `io_uring`. Þegar aðeins `epoll` er notað þarf forritið að slökkva á sjálfgefnum eiginleikum þessarar bókar og `hio` og virkja `hio/epoll`.

```rust
//! Sjálfstillandi einhóls áætlandi: fáa leigu, skrá fyrsta stafs seinkun, meðhöndla straumtakmörkunarkólnun og lesa skyggu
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

  // Biðja um fyrsta tiltækt hólf með New forrang
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Tilkynna TTFT skyndilega þegar fyrsta gildu svargögn berast
    lease.on_first_byte(Duration::from_millis(120));
    // Simulea að hólfið hvatti 429 straumtakmörkun og færi mælandi kólnunartíma
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // Við endurprófun sleppa yfir kólað hólfið og áætla strax til annars heilsusam hólfs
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

Keyra dæmi:

```bash
cargo run -p auto_conc --example sim
```

## Viðmót

### Hub

Sjálfstillandi samhliða áætlandi fyrir fleiri hólfi.

- `Hub::new(slot_cnt, max_conc)`: Stíga áætlandi með sjálfgefinum breytum, tilgreindu fjölda hólfa og heildarsamhliðamörkum
- `Hub::with_cfg(slot_cnt, cfg)`: Stíga áætlandi með eigin stilltu `Cfg`
- `acquire(prio, avoid)`: Biðja um leigu á tiltækum hólfi með forrang, sleppa hólfið í `avoid`, skila `Acquire`
- `snap()`: Skila heildarskyggu `HubSnap` (núverandi samhliðufjöldi, straumfjöldi í vinnslu, núverandi gluggi og `cap`, söguleg hámark, biðraðfjöldi, lifandi hólfi, safnaður orðtakafjöldi)
- `slot_snap(slot)`: Skila `SlotSnap` skyggu fyrir tilgreint hólf

### Cfg og DEFAULT_MAX

Stillingar áætlands:

- `DEFAULT_MAX`: Sjálfgefið heildarsamhliðamörk `4096` (einhólf rannsakar ennþá frá `1`)
- `max_conc`: Heildarsamhliðamörk
- `probe_step`: Lágmarksmillibili við gluggaaukningu þegar gögn eru staðfest og kerfið heilbratt (sjálfgefið `1s`, ef sett á `0` er gluggi stækkaður eingöngu í takt við fyrsta bita)
- `base_cool` / `max_cool`: Grunn- og hámarks kólnunartími straumtakmörkunar (sjálfgefið `1s` til `30s`)
- `pace_gap`: Lágmark millibili milli samfelldra senda á sama hólfi (sjálfgefið `25ms`)

### Acquire og Lease

- `Acquire::Lease(lease)`: Fengin hlaðaleiga; `slot()` skilar hlaðavísun, `on_first_byte(ttft)` endurrækir seinkunargrunnlínu og leysir upp skammstök-gluggaaukningu þegar fyrsta svargögn berast, `settle(outcome)` lokar úr þessari beiðning og skilar hvíldargreiningu
- `Acquire::Exhausted`: Lifandi hólfi eru til en öll dulkóðuð af `avoid`
- `Acquire::AllDead`: Öll hólfi varanlega óvirk (eða fjöldi hólfa er `0`)

`Lease` skilgripur sjálfkrafa sem `Outcome::Abort` ef hún er fengin út án þess að `settle` sé kallað.

### Outcome

Útkoma beiðna:

- `Outcome::Ok { tok }`: Beiðnin tókst og orðtökur safnaðar
- `Outcome::Congest { severity, retry_after, tok }`: Straumtakmörkun, ofburð eða nettitrillur, kveikir á gluggaafbætingu og kólnun
- `Outcome::Abort`: Staðbundin hætting eða ótraffíllur mistök, einungis skila hólfi án gluggaminnkun
- `Outcome::Dead { code }`: Staðfesting eða kvóti varanlega ógild (t.d. HTTP 401–403), varanlega einangra hólfið

### Prio, Phase og SlotSet

- `Prio`: Þrígild stríkt forrang í beiðnabíó, í röð `Retry` (endurprófun), `Cont` (framhald fleiri umburðastigum) og `New` (nýtt verkefni)
- `Phase`: þrengslufas slóðar, innifalið `Idle`, `Fast` (hratt upphaf), `Probe`, `Cruise`, `Cool`, `Recover` og `Dead`
- `SlotSet`: Þétt bitamynd sem skráir hólfið sem beiðni hefur reynt, `<= 64` hólfi öll innfelld án góðs umdæmi

## Virkni

- Gagna-drifin skammstök: Hver hlað fer í `Fast` skipti þegar `Idle` sendir fyrstu beiðninguna, byrjar frá `1` og leyfir aðeins `1` óstaðfærða beiðingu á ferðinni samtímis; þegar fyrsta svargögn berast og síðasta gluggaaukning var ekki fyrr en `probe_step` (sjálfgefið `1` sekúnda, hægt að setja á `0`) eykst um `1` og næsta samleið er sleppt, allt til þess að fyrsta þjöppun eða villa kemur fram
- Strauma-ankrið baktré: Hverju skýrri villu eða seinni þjöppun sem á sér stað í `Fast` skipti lokið er skammstök strax og baktré keyrt; samlíka hlaðavillur draga aðeins einu sinni úr glugga, neðri mörk eru ankringdu að fjölda sárra beiðinga á ferðinni sem hafa fengið fyrsta svargögn, til að forðast samkeðja gluggakorkun
- Einkvæm rannsóknarendurhæfing: Eftir hvíld er farið í `Recover` skipti, þar sem aðeins `1` óstaðfærð beiðning er sleppt til að staðfesta endurhæfingu uppstreymi; þegar fyrsta svargögn berast er farið í `Cruise` og allur gluggi er leystur
- Þrígild O(1) biðraðir og ein tími: Nota hólfs-slab og einn tímasveim, O(1) eyðing við hættingu eða tímauppgögnun Future, engin bakgrunnsglæfing
