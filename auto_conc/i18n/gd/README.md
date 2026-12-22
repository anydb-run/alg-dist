# auto_conc

Suacheadair fiteagach co-ghnàthach airson gairmichean co-ghnàthach le ioma-eileamaid is ioma-thokaine, a' ruith air an ruith-ealair asinkroneach aon-ghùil [hio](https://docs.rs/hio).

Bidh fìor stairsneach cuingealachaidh reata nan seirbheisean uaisle a' atharrachadh gu dinamach le ùine agus cuota iuchair; bidh àireamh co-shreath stèidhichte an dàrna cuid a' call troimhe no a' toirt air cuingealachadh tachairt a-rithist is a-rithist.

Bidh `auto_conc` a' lorg na h-ìre co-shreath as àirde gu neo-eisimeileach airson gach sloc a' tòiseachadh bho `1`, a' gleusadh na h-uinneige gu rèidh a rèir gluasad latency a' chiad bhaidht agus toraidhean freagairt, agus a' tionndadh is a' dealachadh sloc nuair a thachras cuingealachadh no fàilligeadh maireannach.

## Cleachdadh

Tha Linux a’ cur `hio/uring` an gnìomh mar roghainn àbhaisteach. Nuair a chuireas an aplacaid `hio/epoll` an gnìomh aig an aon àm, ma chuireas an cridheach no an còmhdach `io_uring` à bith, tionndaidhidh e gu fèin-obrachail air ais gu `epoll` rè ruith. Nuair a thathar a’ cleachdadh `epoll` a-mhàin, feumaidh an aplacaid feartan àbhaisteach a’ leabhair seo agus `hio` a chur dheth, agus `hio/epoll` a chur an gnìomh.

```rust
//! Taisbeanadh sgeidealadh fèin-ghleusta aon-sloic: faigh lease, aithris ùine a' chiad bhaidht, làimhseachadh fuarachadh cuingealachaidh agus leughadh snapshot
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

  // Iarr a' chiad sloc a tha ri fhaighinn le prìomhachas New
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Cuir a' chosgais TTFB an ceàrr sa bhad nuair a gheibhear an dàta freagairt earbsach
    lease.on_first_byte(Duration::from_millis(120));
    // Dèan samhladh air an t-sloc seo a' toirt air cuingealachadh 429 tachairt agus faigh ùine fuarachaidh a thathar a' moladh
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // Nuair a nì thu ath-sgeideal, thoir seachad sloc a tha air fuarachadh agus sgeidil sa bhad gu sloc fallain eile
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

Ruith an eisimpleir:

```bash
cargo run -p auto_conc --example sim
```

## Eadar-aghaidh

### Hub

Ionad sgeidealadh co-shreath fèin-ghleusta ioma-sloc.

- `Hub::new(slot_cnt, max_conc)`: Cruthaich sgeidealadair le paramadairean bunaiteach, àireamh sloc ainmichte agus crìoch co-shreath cruinneil
- `Hub::with_cfg(slot_cnt, cfg)`: Cruthaich sgeidealadair le `Cfg` gnàthaichte
- `acquire(prio, avoid)`: Iarr lease air sloc a tha ri fhaighinn a rèir prìomhachas, thoir seachad sloc ann an `avoid`, agus till `Acquire`
- `snap()`: Till snapshot cruinneil geàrr-chunntas `HubSnap` (co-shreath làithreach, àireamh nan sruth a chaidh a-steach, an uinneag làithreach agus `cap`, am binne as àirde gu ruige seo, àireamh sa chiudha, àireamh sloc beò, àireamh iomlan thòcan)
- `slot_snap(slot)`: Till snapshot `SlotSnap` airson an t-sloc ainmichte

### Cfg agus DEFAULT_MAX

Rèiteachadh pharamadairean an sgeidealadair:

- `DEFAULT_MAX`: A' chrìoch cho-shreath chruinneil bhunaiteach `4096` (bidh sloc singilte fhathast a' tòiseachadh a' lorg bho `1`)
- `max_conc`: A' chrìoch iomlan cho-shreath chruinneil
- `probe_step`: an eadar-ama as lugha airson an uinneig a leudachadh nuair a tha an dàta dearbhte agus slàinteil (mar dhùil `1s`, ma shuidheachaidh tu `0` gun a bhith a' leudachadh ach a-mhàin a rèir riatham ruigsinneachd a' chiad bhaid)
- `base_cool` / `max_cool`: Ùine fuarachaidh bunaiteach agus ùine as àirde airson cuingealachadh (bunaiteach `1s` gu `30s`)
- `pace_gap`: An t-eadar-àm as lugha eadar peacaidean leantainneach air an aon sloc (bunaiteach `25ms`)

### Acquire agus Lease

- `Acquire::Lease(lease)`: an lìos slòta a chaidh fhaighinn; `slot()` a' till comharra an slòta, `on_first_byte(ttft)` a' ùrachadh bun-lìne dàil agus a' fuasgladh leudachadh tòise sgiobhta nuair a gheibhear an dàta freagairt ciùil-chinn, `settle(outcome)` a' seata a' chlàraimh an iarrtais seo agus a' till facal-adhairt fiùghantais
- `Acquire::Exhausted`: Tha sloc beò fhathast, ach tha iad uile air an còmhdachadh le `avoid`
- `Acquire::AllDead`: Tha gach sloc air a chur à comas gu maireannach (no is e `0` an àireamh sloc)

Nuair a thèid `Lease` a thilgeil mus tèid `settle` a ghairm, tillidh e an cuota gu fèin-ghluasadach mar `Outcome::Abort`.

### Outcome

Fios-air-ais socrachadh iarrtais:

- `Outcome::Ok { tok }`: Tha an t-iarraidh soirbheachail agus a' cruinneachadh àireamh nan tòcan
- `Outcome::Congest { severity, retry_after, tok }`: Cuingealachadh reata, cus luchd no crathadh lìonra, a' toirt air an uinneag a dhol air ais agus fuarachadh
- `Outcome::Abort`: Sgur dhen ionad no fàilligeadh nach eil na chuingealachadh, cha till ach an sloc gun an uinneag a lughdachadh
- `Outcome::Dead { code }`: Fàilligeadh maireannach de dhearbhadh no cuota (mar HTTP 401–403), a' dealachadh an t-sloc seo gu maireannach

### Prio, Phase agus SlotSet

- `Prio`: Trì ìrean de phrìomhachas teann ann an ciudha iarrtais, ann an òrdugh `Retry` (ath-sgeideal), `Cont` (leantainn air adhart le ioma-chuairt) agus `New` (gnìomh ùr)
- `Phase`: ìre dùmhlachaidh nan slot, a' gabhail a-steach `Idle`, `Fast` (tòiseachadh luath), `Probe`, `Cruise`, `Cool`, `Recover` agus `Dead`
- `SlotSet`: Bitmap dlùth a chlàraicheas na sloc a chaidh fheuchainn le aon iarraidh; le `<= 64` sloc tha a h-uile càil in-loidhne gun roinn air a' chruach

## Innleachd

- Tòise sgiobhta air a stiùireadh le dàta: gach slòta, às deidh a' chiad iarrtas a chur bho `Idle`, thèid a-steach don ìre `Fast`, a' tòiseachadh aig `1`, a' cumail aig a' char as motha `1` iarrtas san-adal gun dàta freagairt earbsach fhaighinn fhathast; nuair a gheibhear an dàta freagairt ciùil-chinn agus nach eil nas lugha na `probe_step` (mar dhùil `1` diog, is urrainn `0` a shuidheachadh) bhon leudachadh mu dheireadh, cuir `1` ris agus leig an ath shònraiche troimhe, gus an tèid congast no mearachd fhaicinn an toiseach
- Fiùghantais air a sèideadh ris an t-sruth: ma thachras mearachd sgaoilte sam bith no congast às deidh sin san ìre `Fast`, cuiridh e stad air tòise sgiobhta sa bhad agus fiùghainn; mearachd co-shìos aig an aon ginealach a' dìth an uinneig aon turas a-mhàin, bun-sheasamh air a sèideadh ri àireamh nan iarrtas san-adal a dh'fhaigh an dàta freagairt ciùil-chinn, gus sgur na sèine lùbadh na h-uinneig a shealltainn
- Ath-thòiseachadh le aon tharsainn: às deidh an ùine fiùghantais, thèid a-steach don ìre `Recover`, a' leig a-mach aon iarrtas nach eil air a dhearbhadh a-mhàin gus ath-thòiseachadh os a' chionn a dhearbhadh, agus às deidh an dàta freagairt ciùil-chinn a ghabhail, thèid a ghluasad gu `Cruise` gus gach uinneig a fhosgladh
- Ciudha O(1) le trì ìrean agus aon timer: cleachdaidh e slab sloc agus aon inneal-dùisgidh timer; nuair a thèid Future a chur dheth no a thilgeil air sgàth ùine, thèid a thoirt air falbh ann an O(1), gun aoidion sa chùlaibh
