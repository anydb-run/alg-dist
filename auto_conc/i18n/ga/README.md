# auto_conc

Sceadaitheoir comhthreomhar uilsheasmhach do ghairmtheachtaí comhthreomhara il-comhéagsúir agus il-lorgán, ag rith ar rithchóras asioncronach aon-ChRN [hio](https://docs.rs/hio).

Is minic a athraíonn fíorthairseacha teorannaithe ráta na seirbhíse bun an tsreafa le himeacht ama agus le cuóta an eochair, agus bíonn líon seasta comhthráthachta ag cur tríscaoilte amú nó ag spreagadh teorannaithe ráta arís agus arís eile.

Déanann `auto_conc` iniúchadh neamhspleách ar an teorainn chomhthráthachta ó `1` do gach sliotán, ag coigeartú na fuinneoige go réidh de réir treocht mhoille an chéad chomhartha agus torthaí na bhfreagairtí, agus aistríonn sé agus déanann sé sliotáin a leithlisiú nuair a bhíonn teorannú ráta nó maimh bhuan ann.

## Úsáid

Tá `hio/uring` cumraithe go réamhshocraithe ag Linux. Tar éis d’fheidhmchlár `hio/epoll` a chur i bhfeidhm ag an am céanna, má dhíchumasóidh an chroí nó an t-iompar `io_uring`, fillfidh sé go huathoibríoch ar `epoll` le linn feidhmithe. Nuair a úsáidtear `epoll` amháin, ní mór don fheidhmchlár gnéithe réamhshocraithe an leabhraigh seo agus `hio` a dhíchumasú, agus `hio/epoll` a chur i bhfeidhm.

```rust
//! Taispeántas sceidealaithe oiriúnaithigh aon-sliotáin: léas a fháil, am an chéad bheart a thuairisciú, fuarú teorannaithe ráta a láimhseáil agus léargas a léamh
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

  // Iarr an chéad sliotán atá ar fáil le tosaíocht New
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // A thuairiscigh ar an am céad-mhullaig go tapa nuair a fhágtar an chéad chuid dhátar freagra bailí
    lease.on_first_byte(Duration::from_millis(120));
    // Déan aithris ar an sliotán seo ag spreagadh teorannaithe ráta 429 agus faigh an fad fuaraithe a mholtar
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // Nuair a dhéantar iarracht arís, scipeáil sliotáin atá fuaraithe cheana féin agus déan sceidealú láithreach ar shliotán sláintiúil eile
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

Rith an sampla:

```bash
cargo run -p auto_conc --example sim
```

## Comhéadan

### Hub

Ionad sceidealaithe comhthráthachta oiriúnaithigh il-sliotán.

- `Hub::new(slot_cnt, max_conc)`: cruthaigh sceidealóir le paraiméadair réamhshocraithe, le líon sonraithe sliotán agus le teorainn chomhthráthachta domhanda
- `Hub::with_cfg(slot_cnt, cfg)`: cruthaigh sceidealóir le `Cfg` saincheaptha
- `acquire(prio, avoid)`: iarr léas ar shliotán atá ar fáil de réir tosaíochta, scipeáil sliotáin atá in `avoid`, agus seol ar ais `Acquire`
- `snap()`: seol ar ais léargas comhcheangailte domhanda `HubSnap` (comhthráthacht reatha, líon na sruthanna atá tosaithe, an fhuinneog reatha agus `cap`, buaic stairiúil, líon na scuaine, líon na sliotán beo, líon carnach na gcomharthaí)
- `slot_snap(slot)`: seol ar ais léargas `SlotSnap` don sliotán sonraithe

### Cfg agus DEFAULT_MAX

Cumraíocht pharaiméadair an sceidealóra:

- `DEFAULT_MAX`: an teorainn chomhthráthachta dhomhanda réamhshocraithe `4096` (tosaíonn gach sliotán fós ag iniúchadh ó `1`)
- `max_conc`: an teorainn iomlán chomhthráthachta dhomhanda
- `probe_step`: an tairim is lú le haghaidh leathnú an fhinneoige nuair atar an t-athrús dearctha agus sláintiúil (réamhshocraithe `1s`, má shocraítear `0` leathnaítear go hiomlán de réir ritim chéad-mhullaig a bheith ag dul isteach)
- `base_cool` / `max_cool`: fad bunúsach agus uasteorainn fuaraithe teorannaithe ráta (réamhshocrú `1s` go `30s`)
- `pace_gap`: an t-achar íosta idir seoltaí comhleanúnacha ar an sliotán céanna (réamhshocrú `25ms`)

### Acquire agus Lease

- `Acquire::Lease(lease)`: séasad an chosáin a ghabhtar; `slot()` a thabhairt ar shleas an chosáin, `on_first_byte(ttft)` a nuashonrú an bonn-líne déine agus leathnú toscaigh ghearra a scaoileadh nuair a fhágtar an chéad chuid dhátar freagra, `settle(outcome)` a sháraigh an t-iarratas seo agus comhartha fuarúcháin a fhilleadh
- `Acquire::Exhausted`: tá sliotáin bheo fós ann, ach tá siad go léir clúdaithe ag `avoid`
- `Acquire::AllDead`: tá gach sliotán díchumasaithe go buan (nó is é `0` líon na sliotán)

Má chaitear `Lease` amach sula nglaotar ar `settle`, filleann sé an cuóta go huathoibríoch mar `Outcome::Abort`.

### Outcome

Aiseolas socraithe iarratais:

- `Outcome::Ok { tok }`: d'éirigh leis an iarratas agus carnadh líon na gcomharthaí
- `Outcome::Congest { severity, retry_after, tok }`: teorannú ráta, ró-ualach nó luaineacht líonra, a spreagann cúlú fuinneoige agus fuarú
- `Outcome::Abort`: cealú áitiúil nó teip nach bhfuil de bharr plódaithe, ní fhilltear ach an sliotán agus ní laghdaítear an fhuinneog
- `Outcome::Dead { code }`: teip bhuan ar fhíordheimhniú nó ar chuóta (m.sh. HTTP 401–403), déantar an sliotán sin a leithlisiú go buan

### Prio, Phase agus SlotSet

- `Prio`: trí leibhéal tosaíochta dochta i scuaine na n-iarratas, in ord `Retry` (iarracht arís), `Cont` (atosaigh ilbhabhta) agus `New` (tasc nua)
- `Phase`: céim phlódaithe na sliotán, lena n-áirítear `Idle`, `Fast` (tús tapa), `Probe`, `Cruise`, `Cool`, `Recover` agus `Dead`
- `SlotSet`: mapa giotán dlúth a thaifeadann na sliotáin a rinneadh iarracht orthu in aon iarratas amháin; le `<= 64` sliotán tá gach rud inlíne gan leithdháileadh carn

## Meicníocht

- Toscaigh ghearr bhunaithe ar dháta: téann gach cosán isteach sa chéad cheann `Fast` tar éis an chéad iarratas a chur amach ón gceann `Idle`, ag tosú ó `1`, agus ní bhíonn níos mó ná `1` iarratas in-aird nach bhfuil dáta bailí faighte aige ag an am céanna; ní bhreosnaítear `1` ar an bhfuinneog agus ní scaoiltear an chomhghaolú eile seachas nuair a fhágtar an chéad chuid dhátar freagra agus a bhíonn `probe_step` (réamhshocraithe `1` soicind, in-socrú le `0`) caite ón leathnú fuinneoige roimhe seo, go dtí go mbíonn coingealtacht nó earráid sa chéad uair ann
- Fuarúcaint bhancáilte sa sreabh: má dhéannann aon earráid sealadach sa chéad cheann `Fast` nó má tharlaíonn coingealtacht ina dhiaidh, stopaíonn an t-osclaíocht ghearr láithreach agus fuaraíonn sé; ní dhíobhalaítear an fhinneog ach uair amháin i ngnáthshaol iarratas comhghaolaithe, agus is é líne is ísle an líon iarratas sa sreabh a fhágan an chéad chuid dhátar freagra, chun leathnú eascaigh sreabhach a sheachaint
- Aisghabháil leathán amháin: tar éis an fuarúcháin a bheith críochnaithe, téann sé isteach sa chéad cheann `Recover`, agus ní scaoiltear ach `1` iarratas neamh-dhearctha chun aisghabháil an uachtair a dheimhniú, agus nuair a fhágtar an chéad chuid dhátar freagra, aistríonn sé go `Cruise` chun an fhinneog iomlán a scaoileadh
- Scuaine O(1) trí leibhéal agus aon-aimseoir: úsáidtear slab sliotán agus aon-mhúscailteoir ama; nuair a chealaítear tasc nó nuair a chaitear `Future` amach de bharr amaithe, baintear amach é in O(1), gan aon sceitheadh cúlra
