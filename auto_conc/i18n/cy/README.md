# auto_conc

Dolydd cyd-gythrydol addasuol ar gyfer galwadau cyd-gythrydol amhryster aml-dolen, yn weithredu ar amser rhedeg asyncron un craidd [hio](https://docs.rs/hio).

Mae terfannau cyfyngwch gwirioneddol gwasanaethau uwchstream yn newid yn ddynamaidd wrth amser a chwestiwn allwedd, felly gall nifer cydamserol sefydlyw naill ai fod yn wastraff cyfudd neu'n achosi cyfyngwch yn barasol.

Mae `auto_conc` yn archwilio terfannau cydamserol yn annibynnol ar gyfer pob slot gan ddechrau o `1`, yn addasu'r ffenestr yn llyfn yn seiliedig ar dybwydd oedi'r tocen cyntaf a chanlyniadau ymateb, ac yn newid a chynryddio slotiau pryd mae cyfyngwch neu wrthdraiad cynhanol ar gael.

## Defnyddio

Mae Linux yn galluogloi `hio/uring` yn rhagosod. Ar ôl i'ch cais hefyd galluogi `hio/epoll`, os bydd y kernel neu'r cynhwysydd yn analluogi `io_uring`, bydd y runtime yn disodli'n awtomatig i `epoll`. Wrth ddefnyddio `epoll` yn unig, bydd angen ar y cais analluogi nodweddion rhagosodedig y llyfrgell hon a `hio`, ac yn galluogi `hio/epoll`.

```rust
//! Dangos trefnu slot sengl addaptidd: cael prydles, adrodd amser y byted cyntaf, prosesu oedi cyfyngwch a darllen sêp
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

  // Cael y slot cyntaf ar gael â blaenoriaeth New
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Adrodd hwyrder y byt cyntaf ar unwaith pan dderbynnir y data ymateb dilys cyntaf
    lease.on_first_byte(Duration::from_millis(120));
    // Simwleiddio slot hwn yn triggio cyfyngwch 429 a chael hyd oedi argymellol
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // Ar ail-ysbryth, trawsio slotiau wedi oedi a threfnu'n syth i slot iach arall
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

Enghraifft weithredol:

```bash
cargo run -p auto_conc --example sim
```

## Rhyngwyneb

### Hub

Canolfan trefnu cydamserol addaptidd aml-slot.

- `Hub::new(slot_cnt, max_conc)`: creu dargyddwr gyda pharamedrau rhagosodol, nifer o slotiau sefydlol a cheid terfann cydamserol byd-eang
- `Hub::with_cfg(slot_cnt, cfg)`: creu dargyddwr gyda `Cfg` personol
- `acquire(prio, avoid)`: gwneud cais am brydles slot ar gael yn ôl blaenoriaeth, trawsio slotiau mewn `avoid`, a dychwelyd `Acquire`
- `snap()`: dychwelyd sêp crynhoi byd-eang `HubSnap` (cydamseroldeb cyfredol, nifer sydd wedi cychwyn, ffenestr gyfredol a `cap`, copa hanes, nifer yn y cilin, nifer o slotiau byw, nifer gyfanswm tocynnau)
- `slot_snap(slot)`: dychwelyd sêp `SlotSnap` ar gyfer y slot sefydlol

### Cfg a DEFAULT_MAX

Canfигurasiwn paramedrau'r dargyddwr:

- `DEFAULT_MAX`: terfann byd-eang rhagosodol ar gyfer cydamseroldeb `4096` (mae slot sengl yn parhau i archwilio gan ddechrau o `1`)
- `max_conc`: terfann gyddasol cydamseroldeb byd-eang
- `probe_step`: y gwahaniaeth lleiaf rhwng estynniadau'r ffenestr pan fo'r data wedi'i gadarnhau ac mae'n iach (ddiofyn `1s`, os osodir `0` yna estynir y ffenestr yn unig yn ôl rythm cyrraedd y byt cyntaf)
- `base_cool` / `max_cool`: hyd oedi sylfaenol ac uchaf ar gyfer cyfyngwch (rhagosodiadol `1s` i `30s`)
- `pace_gap`: pellter lleiaf rhongw cyd-derbyn o deunydd ar yr un slot (rhagosodiadol `25ms`)

### Acquire a Lease

- `Acquire::Lease(lease)`: hymlas y slot a gyrhaeddir; `slot()` yn dychwelyd swb-nifer y slot, `on_first_byte(ttft)` yn diweddaru'r sylfaen hwyrder a chludo estynniad cyflym y dechrau ar dderbyn y data ymateb cyntaf, `settle(outcome)` yn cau'r cais hwn ac yn dychwelyd hysbysiad oeri
- `Acquire::Exhausted`: mae slotiau byw o hyd, ond mae `avoid` wedi'u gorchuddio'n gyflwynol
- `Acquire::AllDead`: mae pob slot wedi'i atal yn barthol (neu mae nifer y slotiau yn `0`)

Pryd caiff `Lease` ei daflod cyn galw `settle`, mae'n dychwelyd y chweil yn awtomatig fel `Outcome::Abort`.

### Outcome

Adborth gorffennu cais:

- `Outcome::Ok { tok }`: llwyddo cais a chasglu nifer tocynnau
- `Outcome::Congest { severity, retry_after, tok }`: cyfyngwch, gorlwyth neu gyfaddasol rhwydweithio, triggio ad-dychwelyd ffenestr a oedi
- `Outcome::Abort`: canslo lleol neu fethiant heb gyfaddasu, dychwelyd slot heb leihau ffenestr
- `Outcome::Dead { code }`: methiant adnabod neu chweil cynhanol (e.e. HTTP 401–403), cynryddio'r slot yn barthol

### Prio, Phase a SlotSet

- `Prio`: tair lefel blaenoriaeth rigorus mewn cilin cais, yn y drefn `Retry` (ail-gais), `Cont` (parhau amgylchyn am drosi) a `New` (tasg newydd)
- `Phase`: Cam cyntedd y slot, gan gynnwys `Idle`, `Fast` (cychwyn cyflym), `Probe`, `Cruise`, `Cool`, `Recover` a `Dead`
- `SlotSet`: map bit cyfaddasol o slotiau a drefnodd gan gais sengl, `<= 64` slot cyfanwediol heb araniad stac

## Mecanweithiau

- Dechrau cyflym gorthrwydd data: ar ôl i bob slot anfon ei gais cyntaf o `Idle`, mae'n myned i'r cam `Fast`, yn dechrau o `1`, gan gadw dim mwy na `1` cais mewn cylch heb dderbyn data dilys ar un pryd; yn unig ar dderbyn y data ymateb cyntaf a phasiant o leiaf `probe_step` (ddiofyn `1` eiliad, gellir ei osod i `0`) ers yr estynniad diwethaf, ychwanegir `1` ac atebir y cais cyfaddawr nesaf, nes hyd yn oedd ffactor neu wall cyntaf
- Cyfaddawediad cyfyngiad mewn llif: os digwydd gwall chwiladol o unrhyw fath yn y cam `Fast` neu ffactor ymhellach, caiff y dechrau cyflym ei orfod yn syth ac atgofir; gwallau cyfaddawediad yr un genhedigaeth yn tynnu'r ffenestr unwaith yn unig, gyda'r gwrthrych isaf wedi'i benyd i nifer y ceisiadau mewn llif sydd wedi derbyn y data ymateb cyntaf, i atal cynhaen syth o leihau'r ffenestr
- Adferiad prynnod unig: ar ôl i'r oeri gorffen, mae'n myned i'r cam `Recover`, gan ganiatáu dim ond `1` cais heb ei gadarnhau i brawf adferiad yr uwch, ac ar ôl derbyn y data ymateb cyntaf yna caiff ei drostynd i `Cruise` i ddatgloi'r holl ffenestr
- Cilin sêp O(1) a thawr ymlaen sengl: defnyddio slab slot a dawr ymlaen sengl, tynnu O(1) pryd canslo tasg neu amser terfyn taflod Future, heb loch yn y cefndir
