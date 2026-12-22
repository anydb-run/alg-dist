# auto_conc

Adaptīvs vienlaicīgo izsaukumu plānotājs vairākām saskarnēm un vairākiem žetoniem, kas darbojas [hio](https://docs.rs/hio) vienkodola asinhronajā izpildes vidē.

Augšupējo pakalpojumu reālie ātruma ierobežošanas sliekšņi bieži mainās laika gaitā un atkarībā no atslēgas kvotas, tāpēc fiksēts vienlaicības skaits vai nu izšķērdē caurlaidspēju, vai atkārtoti ierosina ātruma ierobežošanu.

`auto_conc` katram slotam neatkarīgi sāk zondēt vienlaicības augšējo robežu no `1`, vienmērīgi pielāgo logu atbilstoši pirmā baita aiztures tendencei un atbildes rezultātiem, kā arī ātruma ierobežošanas vai pastāvīgas atteices gadījumā pārslēdz un izolē slotu.

## Lietošana

Linux pēc noklusējuma ir iespējots `hio/uring`. Ja lietojumprogramma vienlaikus iespējo `hio/epoll`, un kodols vai konteiners atspējo `io_uring`, izpildlaikā tā automātiski pāries uz `epoll`. Ja tiek izmantots tikai `epoll`, lietojumprogrammai jāizslēdz šīs bibliotēkas un `hio` noklusējuma funkcijas un jāiespējo `hio/epoll`.

```rust
//! Adaptīvas vienas slotes plānošanas demonstrācija: iegūt nomu, ziņot pirmā baita laiku, apstrādāt ātruma ierobežošanas atdzišanu un nolasīt momentuzņēmumu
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

  // Pieprasīt pirmo pieejamo slotu ar New prioritāti
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Paziņot par laiku līdz pirmajam bajtam (TTFB), tiklīdz saņemts pirmais derīgais atbilžu dati
    lease.on_first_byte(Duration::from_millis(120));
    // Simulēt šī slota 429 ātruma ierobežošanas ierosināšanu un iegūt ieteicamo atdzišanas ilgumu
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // Atkārtojot, izlaist atdzesētos slotus un nekavējoties plānot uz citu veselīgu slotu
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

Palaist piemēru:

```bash
cargo run -p auto_conc --example sim
```

## Saskarne

### Hub

Daudzslotu adaptīvais vienlaicības plānošanas centrs.

- `Hub::new(slot_cnt, max_conc)`: izveidot plānotāju ar noklusējuma parametriem, norādītu slotu skaitu un globālo vienlaicības augšējo robežu
- `Hub::with_cfg(slot_cnt, cfg)`: izveidot plānotāju ar pielāgotu `Cfg`
- `acquire(prio, avoid)`: pēc prioritātes pieprasīt pieejamā slota nomu, izlaižot `avoid` esošos slotus, atgriež `Acquire`
- `snap()`: atgriež globālu kopsavilkuma momentuzņēmumu `HubSnap` (pašreizējā vienlaicība, jau uzsākto plūsmu skaits, pašreizējais logs un `cap`, vēsturiskais maksimums, rindā esošo skaits, dzīvo slotu skaits, uzkrātais tokenu skaits)
- `slot_snap(slot)`: atgriež norādītā slota `SlotSnap` momentuzņēmumu

### Cfg un DEFAULT_MAX

Plānotāja parametru konfigurācija:

- `DEFAULT_MAX`: noklusējuma globālā vienlaicības augšējā robeža `4096` (viens slots joprojām sāk zondēšanu no `1`)
- `max_conc`: globālā kopējā vienlaicības augšējā robeža
- `probe_step`：minimālais loga paplašināšanas intervāls, kad dati apstiprināti un sistēma vesela (noklusējumā `1s`; iestatot `0`, paplašināšana notiek tikai pēc pirmā borta ierašanās ritma)
- `base_cool` / `max_cool`: ātruma ierobežošanas atdzišanas bāzes un maksimālais ilgums (noklusējums no `1s` līdz `30s`)
- `pace_gap`: minimālais intervāls starp secīgiem pieprasījumiem vienā slotā (noklusējums `25ms`)

### Acquire un Lease

- `Acquire::Lease(lease)`：iegūtais slotu nomas līgums; `slot()` atgriež slota indeksu, `on_first_byte(ttft)` atjauno aizkavējuma bāzi un atbloķē ātrās starta loga paplašināšanu, tiklīdz saņemts pirmais atbilžu dati, `settle(outcome)` noslēdz šo pieprasījumu un atgriež atvilces perioda norādi
- `Acquire::Exhausted`: vēl ir dzīvi sloti, bet visus jau nosedz `avoid`
- `Acquire::AllDead`: visi sloti ir pastāvīgi atslēgti (vai slotu skaits ir `0`)

Ja `Lease` tiek izmests pirms `settle` izsaukšanas, tas automātiski atgriež kvotu kā `Outcome::Abort`.

### Outcome

Pieprasījuma nokārtošanas atgriezeniskā saite:

- `Outcome::Ok { tok }`: pieprasījums sekmīgs un uzkrāj tokenu skaitu
- `Outcome::Congest { severity, retry_after, tok }`: ātruma ierobežošana, pārslodze vai tīkla svārstības, ierosina loga atkāpšanos un atdzišanu
- `Outcome::Abort`: lokāla atcelšana vai ar sastrēgumu nesaistīta kļūme, tikai atgriež slotu, nesamazinot logu
- `Outcome::Dead { code }`: autentifikācijas vai kvotas pastāvīga atteice (piem., HTTP 401–403), pastāvīgi izolē šo slotu

### Prio, Phase un SlotSet

- `Prio`: pieprasījumu rindas trīs līmeņu stingrā prioritāte, secībā `Retry` (atkārtošana), `Cont` (vairāku kārtu turpināšana) un `New` (jauns uzdevums)
- `Phase`: slota sastrēguma fāze, ietver `Idle`, `Fast` (ātrā palaišana), `Probe`, `Cruise`, `Cool`, `Recover` un `Dead`
- `SlotSet`: kompakta bitkarte viena pieprasījuma jau izmēģinātajiem slotiem, `<= 64` sloti pilnībā iekļauti bez kaudzes atmiņas piešķires

## Mehānisms

- Datu vadīta ātrā uzsākšana: katrai slotai, sūtīt pirmo pieprasījumu no `Idle` stāvokļa, pāriet uz `Fast` fāzi, sāk no `1`, vienlaikus saglabā ne vairāk kā `1` neapstiprinātu pieprasījumu ceļā; saņemot pirmos atbilžu datus un, ja laiks kopš iepriekšējās paplašināšanas nav mazāks par `probe_step` (noklusējumā `1` sek., var iestatīt `0`), palielina par `1` un atļauj nākamo paralēlo, līdz parādās pirmais sastrēgums vai kļūda
- Plūsmas pievienota atvilkšana: `Fast` fāzē jebkura īslaicīga kļūda vai sekojošs sastrēgums uzreiz noslēdz ātro uzsākšanu un veic atvilkšanu; tā paša paaudzes paralēlas kļūdas samazina logu tikai reizi, apakšējā robeža pievienota pie plūsmā esošo pieprasījumu skaita, kas jau saņēmuši pirmos atbilžu datus, lai novērstu kaskādes sniegdrāna loga sarukšanu
- Viencēliena sonde atjaunošana: pēc atvilces perioda pārejas uz `Recover` fāzi, atļauj tikai `1` neapstiprinātu pieprasījumu, lai pārliecinātos par augšstrāvas atjaunošanos; pēc pirmo atbilžu datu saņemšanas pāriet uz `Cruise` un atbloķē visu logu
- Trīs līmeņu O(1) rinda un viens taimeris: izmanto slotu slab un vienu taimera modinātāju; uzdevuma atcelšanas vai noilguma dēļ izmetot Future, tas tiek izņemts O(1) laikā bez fona noplūdēm
