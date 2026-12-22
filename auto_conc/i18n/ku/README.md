# auto_conc

Plansazkerekî hevrêzbûnê yê adaptîf ji bo bangên hevrêz ên bi gelek rûkar û tokenan, ku li ser runtimeya async a yek-navok [hio](https://docs.rs/hio) dimeşe.

Sînorê rastîn ê rêjeyê yê karûbarê jorîn pir caran bi dem û kotaya kilîdê re bi awayekî dînamîk diguhere; hejmara hevdem a sabît an jêhatîbûnê (throughput) winda dike, an jî berdewam sînorê rêjeyê dide destpêkirin.

`auto_conc` ji bo her slotê bi serbixwe ji `1` dest pê dike sînorê hevdemiyê dipîve, li gorî meyla derengiya byte'a yekem û encama bersivê pencereyê bi nermî rêk dixe, û dema sînorê rêjeyê an têkçûna mayînde çêbibe slotan diguhere û îzole dike.

## Bikaranîn

Linux bi xweberî `hio/uring` çalak dike. Piştî ku sepan herwiha `hio/epoll` çalak dike, heke kernel an konteyner `io_uring` neçalak bike, di dema xebitandinê de bi xweberî vedigere `epoll`. Dema tenê `epoll` tê bikaranîn, divê sepan taybetmendiyên xweber ên vê pirtûkxaneyê û `hio` bigire û `hio/epoll` çalak bike.

```rust
//! Demo ya plansazkirina adaptîv a yek-slot: wergirtina kirê, ragihandina dema byte'a yekem, rêvebirina sarbûna sînorê rêjeyê û xwendina snapshot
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

  // Bi pêşîniya New slotê yekem ê berdest daxwaz bike
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // dema ku daneyên yekem ên bersiva derbasîbûyî hate wergirtin, dema TTFT bi awayekî bilez tê raporkirin
    lease.on_first_byte(Duration::from_millis(120));
    // Simule bike ku ev slot sînorê rêjeyê 429 derdixe holê û dema pêşniyarkirî ya sarbûnê werbigire
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // Di dema dîsa hewlê de slotên sar-bûyî derbas bike, û yekser berê xwe bide slota din a saxlem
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

Meşandina nimûneyê:

```bash
cargo run -p auto_conc --example sim
```

## Navrûk

### Hub

Navenda plansazkirina hevdem a adaptîv a pir-slot.

- `Hub::new(slot_cnt, max_conc)`: plansazkerek bi pîvanên xwerû, bi hejmara slotên diyarkirî û sînorê hevdemiyê yê gerdûnî diafirîne
- `Hub::with_cfg(slot_cnt, cfg)`: plansazkerek bi `Cfg`ya taybet diafirîne
- `acquire(prio, avoid)`: li gorî pêşîniyê kirêya slota berdest daxwaz dike, slotên di `avoid` de derbas dike, û `Acquire` vedigerîne
- `snap()`: snapshot'a berhevoka gerdûnî `HubSnap` vedigerîne (hevdemiya niha, hejmara herikên ketine, pencereya niha û `cap`, lûtkeya dîrokî, hejmara rêzê, hejmara slotên sax, hejmara tokenên berhevkirî)
- `slot_snap(slot)`: snapshot'a `SlotSnap` ya slota diyarkirî vedigerîne

### Cfg û DEFAULT_MAX

Veavakirina pîvanên plansazkerê:

- `DEFAULT_MAX`: sînorê jorîn ê hevdemiyê yê xwerû `4096` (slotek hîn jî ji `1` dest pê dike dipîve)
- `max_conc`: sînorê jorîn ê giştî yê hevdemiyê
- `probe_step`: navbera herî kurt a firehkirina pencereyê dema ku daneyan hatine piştrastkirin û tendurist in (bi default `1s`, eger wek `0` hate danîn tenê li gorî ritma wergirtina pîleke yekem pencere tê firehkirin)
- `base_cool` / `max_cool`: dema bingehîn û ya jorîn a sarbûna sînorê rêjeyê (xwerû `1s` heta `30s`)
- `pace_gap`: navbera herî kêm a şandina berdewam a pakêtan ji bo heman slotê (xwerû `25ms`)

### Acquire û Lease

- `Acquire::Lease(lease)`: cêdhana slotê hatî wergirtin; `slot()` hejmara slotê vedide, `on_first_byte(ttft)` dema ku pîleke yekem a bersiv hate wergirtin bingeha derengî nû dike û firehkirina destpêka bilez derdixe, `settle(outcome)` vê daxwazê qenc dike û agahdariya serkhûrbûnê vedide
- `Acquire::Exhausted`: hîn slotên sax hene, lê hemû ji aliyê `avoid` ve hatine girtin
- `Acquire::AllDead`: hemû slot bi awayekî mayînde hatine neçalakkirin (an jî hejmara slotan `0` ye)

`Lease` dema berî bangkirina `settle` were avêtin, bixweber li gorî `Outcome::Abort` kotayê vedigerîne.

### Outcome

Fîdbaka bi dawîkirina daxwazê:

- `Outcome::Ok { tok }`: daxwaz serkeftî bû û hejmara tokenan kom dike
- `Outcome::Congest { severity, retry_after, tok }`: sînorê rêjeyê, zêdebarkirin an hejîna torê; vegerandina pencereyê û sarbûnê dide destpêkirin
- `Outcome::Abort`: betalkirina lokal an têkçûna ne-congestion; tenê slotê vedigerîne û pencereyê teng nake
- `Outcome::Dead { code }`: nasname an kota bi awayekî mayînde betal bûye (wek HTTP 401–403), ew slot bi awayekî mayînde îzole dike

### Prio, Phase û SlotSet

- `Prio`: sê astiyên pêşîniya hişk a rêza daxwazan, bi rêzê `Retry` (dîsa hewl), `Cont` (berdewamkirina gelek doran) û `New` (erka nû)
- `Phase`: Qonaxa qebareya slot, tê de `Idle`, `Fast` (destpêka bilez), `Probe`, `Cruise`, `Cool`, `Recover` û `Dead`
- `SlotSet`: bitmapa kompakt a slotên ku di yek daxwazê de hatine ceribandin tomar dike; `<= 64` slot bi tevahî inline in û veqetandina heapê tune

## Mekanîzma

- Destpêka bileza bi daneyan: her slot piştî ku ji `Idle` daxwaza yekem hate danîn, digihêje qonaxa `Fast`, ji `1` dest pê dike, bi hev re herî zêde tenê `1` daxwaza di nav de ye ku hîn daneyên derbasîbûyî negirtiye digire; dema ku pîleke yekem a bersiv hate wergirtin û dema ji firehkirina dawî zêdetirî `probe_step` (bi default `1` çirkeyan, dikare wek `0` were danîn) derbas bibe, `1` zêde dike û daxwaza jêrîn destûyê dide, heya ku carî an qewas yekem derkeve
- Vegerûdana girêdayî nav-rêve: Di qonaxa `Fast` de, her xeleta demeke kurt an baskirina li dû dabeşbûnê, destpêka bilez bi awayekî rastî dawî tîne û vegerandina pencereyê pêk tîne; xeletên paralel ên heman nifşê tenê carekê jî pencereyê kêm dike, sînorê jêrîn girêdayî hejmara daxwazên nav-rêve yên ku daneyên bersiva yekem wergirtiye, ji bo pêşîgirtina kêmûbûna zincîrî ya pencereyê
- Vegerîna piştrastkirinê ya tenê: Piştî dawîbûna sarbûnê, tê qonaxa `Recover`, tenê `1` daxwaza ne-destnîşandî derbas dike da ku vegerandina aliyê jor de piştrast bike, piştî wergirtina daneyên bersiva yekem, dîsa derdikeve `Cruise` û hemû pencereyê vebike
- Rêza sê-astî ya O(1) û yek demjimêrk: slab'a slotan û yek hişyarkerê demjimêrkê bikar tîne; dema erka betal bibe an bi demê derbas bibe û Future were avêtin, bi O(1) tê rakirin, bêleakirina paşperdeyê tune.
