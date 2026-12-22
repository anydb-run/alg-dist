# auto_conc

Shqiptues paralel adaptiv për thirrje paralele me shumë interfaqe dhe shumë tokene, i mbyllur mbi runtime asinkron me një bërthomë [hio](https://docs.rs/hio).

Pragu real i kufizimit të shërbimeve në rrjedhën e sipërme shpesh ndryshon në mënyrë dinamike me kohën dhe kuotën e çelësit; një numër fiks konkurrence ose humbet xhiron, ose shkakton vazhdimisht kufizim.

`auto_conc` për çdo slot në mënyrë të pavarur fillon të provojë kufirin e konkurrencës nga `1`, rregullon butësisht dritaren sipas trendit të vonesës së bajtit të parë dhe rezultatit të përgjigjes, dhe kalon e izolon slotet kur ndodh kufizim ose dështim i përhershëm.

## Përdorimi

Linux e aktivizon në mënyrë të parazgjedhur `hio/uring`. Pasi aplikacioni aktivizon njëkohësisht `hio/epoll`, nëse bërthama ose kontejneri e çaktivizon `io_uring`, gjatë ekzekutimit do të bëhet automatikisht kalimi te `epoll`. Kur përdoret vetëm `epoll`, aplikacioni duhet të çaktivizojë veçoritë parazgjedhure të kësaj biblioteke dhe të `hio`, si dhe të aktivizojë `hio/epoll`.

```rust
//! Demonstrim i planifikimit adaptiv të një sloti të vetëm: marrja e qirasë, raportimi i kohës së bajtit të parë, trajtimi i ftohjes nga kufizimi dhe leximi i snapshot-it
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

  // Aplikon për slotin e parë të disponueshëm me prioritetin New
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Raporto kohën e parësinjaleve në kohë kur merrhen të dhënat e para të vlefshme të përgjigjes
    lease.on_first_byte(Duration::from_millis(120));
    // Simulo që ky slot shkakton kufizim 429 dhe merr kohëzgjatjen e sugjeruar të ftohjes
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} u tërhoq, cool={wait:?}");
  }

  // Gjatë riprovimit anashkalo slotin e ftohur dhe planifiko menjëherë në një slot tjetër të shëndetshëm
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::Retry, &avoid).await {
    let slot = lease.slot();
    lease.on_first_byte(Duration::from_millis(90));
    lease.settle(Outcome::Ok { tok: 420 });
    println!("riprova u krye me sukses në slotin {slot}");
  }

  let snap = hub.snap();
  println!("peak={} cap={} tok={}", snap.peak, snap.cap, snap.tok);
}
```

Shembull ekzekutimi：

```bash
cargo run -p auto_conc --example sim
```

## Ndërfaqja

### Hub

Qendër e planifikimit adaptiv të konkurrencës për shumë slotë.

- `Hub::new(slot_cnt, max_conc)`：krijon planifikuesin me parametra të parazgjedhur, numrin e dhënë të slotëve dhe kufirin global të konkurrencës
- `Hub::with_cfg(slot_cnt, cfg)`：krijon planifikuesin duke përdorur `Cfg` të personalizuar
- `acquire(prio, avoid)`：kërkon një qira sloti të disponueshëm sipas prioritetit, anashkalon slotët në `avoid` dhe kthen `Acquire`
- `snap()`：kthen snapshot-in përmbledhës global `HubSnap` (konkurrenca aktuale, numri i rrjedhave të hyra, dritarja aktuale dhe `cap`, kulmi historik, numri në radhë, numri i slotëve të gjallë, numri i përgjithshëm i tokenëve)
- `slot_snap(slot)`：kthen snapshot-in `SlotSnap` të slotit të specifikuar

### Cfg dhe DEFAULT_MAX

Konfigurimi i parametrave të planifikuesit：

- `DEFAULT_MAX`：kufiri global i parazgjedhur i konkurrencës `4096` (sloti i vetëm ende fillon të provojë nga `1`)
- `max_conc`：kufiri total global i konkurrencës
- `probe_step`: intervali minimal midis zgjerimeve të dritares kur të dhënat janë konfirmuar dhe shërbimi është shëndetshëm (parazgjedhja `1s`; nëse caktohet `0`, zgjerimi ndodh vetëm sipas ritmit të mbërritjes së parësinjaleve)
- `base_cool` / `max_cool`：kohëzgjatja bazë dhe kufiri maksimal i ftohjes nga kufizimi (parazgjedhur `1s` deri `30s`)
- `pace_gap`：distanca minimale midis dërgimeve të njëpasnjëshme në të njëjtin slot (parazgjedhur `25ms`)

### Acquire dhe Lease

- `Acquire::Lease(lease)`: leja sloti i fituar; `slot()` kthen indeksin e slotit, `on_first_byte(ttft)` azhuron bazën e vonesës dhe deblokon zgjerimin e nisjes së shpejtë kur merrhen të dhënat e para të përgjigjes, `settle(outcome)` mbyll kërkesën aktuale dhe kthen sinjalizimin e ftimit
- `Acquire::Exhausted`：ka ende slotë të gjallë, por të gjithë janë mbuluar nga `avoid`
- `Acquire::AllDead`：të gjithë slotët janë çaktivizuar përgjithmonë (ose numri i slotëve është `0`)

Kur `Lease` hidhet poshtë pa u thirrur `settle`, kuota kthehet automatikisht sipas `Outcome::Abort`.

### Outcome

Feedbacku i shlyerjes së kërkesës：

- `Outcome::Ok { tok }`：kërkesa ka sukses dhe numërohen tokenët
- `Outcome::Congest { severity, retry_after, tok }`：kufizim, mbingarkesë ose dridhje rrjeti; shkakton tërheqje të dritares dhe ftohje
- `Outcome::Abort`：anulim lokal ose dështim jo për shkak të mbingarkesës; kthen vetëm slotin pa e zvogëluar dritaren
- `Outcome::Dead { code }`：dështim i përhershëm i autentikimit ose kuotës (p.sh. HTTP 401–403), izolon përgjithmonë atë slot

### Prio, Phase dhe SlotSet

- `Prio`：tre nivele prioriteti të rreptë të radhës së kërkesave, përkatësisht `Retry` (riprovim), `Cont` (vazhdim i shumë raundeve) dhe `New` (detyrë e re)
- `Phase`: faza e mbingarkesës së slotit, duke përfshirë `Idle`, `Fast` (nisje e shpejtë), `Probe`, `Cruise`, `Cool`, `Recover` dhe `Dead`
- `SlotSet`：bitmap kompakt që regjistron slotët e provuar nga një kërkesë; `<= 64` slotë të gjithë inline pa alokim në heap

## Mekanizmi

- Nisje e shpejtë e drejtuar nga të dhënat: çdo slot, pas dërgimit të kërkesës së parë nga `Idle`, hyn në fazën `Fast` duke filluar nga `1`; njëkohësisht ruajnë më shumë se `1` kërkesë nën rrugë pa të dhëna të vlefshme; shto `1` dhe lejo paralelizmin tjetër vetëm kur merrhen të dhënat e para të përgjigjes dhe koha që është kaluar nga zgjerimi i fundit i dritares është të paktën `probe_step` (parazgjedhja `1` sekondë, mund të caktohet `0`), deri te shfaqja e parë e ngushtimit ose gabimit
- Zbrithje e ankoruar në rrugë: çdo gabim pasqyror gjatë fazës `Fast` ose ngushtim i mëvonshëm e ndalon menjëherë nisjen e shpejtë dhe fillon zbrithjen; gabimet e njëkohëshme brenda gjeneracionit të njëjtë i zbritin dritarën vetëm një herë, kufiri i poshtëm ankorohet te numri i kërkesave në rrugë që kanë marrë të dhënat e para të përgjigjes, për të shmangur zbritjen e dritares në zinxhir
- Ripërkthim me sondë të vetme: pas mbarimit të fazës së ftimit, hyn në fazën `Recover`, lejo vetëm `1` kërkesë pa konfirmim për të verifikuar ripërkthimin e burimit lartësor, dhe pas marrjes së të dhënave të para të përgjigjes kalon në `Cruise` duke deblokuar të gjithë dritarën
- Radhë O(1) me tre nivele dhe një kohëmatës i vetëm：përdor slab slotësh dhe një zgjues të vetëm me kohëmatës; kur një detyrë anulohet ose Future hidhet poshtë për shkak të skadimit, hiqet në O(1), pa rrjedhje në sfond
