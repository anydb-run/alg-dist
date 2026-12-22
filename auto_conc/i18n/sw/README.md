# auto_conc

Mtasiri wa kujirekebisha wa vitumwa vya pamoja, uliobuniwa kwa vitumwa vya pamoja vya vymuungano vingi na tokeni nyingi, unaoendeshwa kwenye mazingira ya uendeshaji ya asyn ya kiini kimoja ya [hio](https://docs.rs/hio).

Viwango halisi vya ukomo wa kasi vya huduma ya juu mara nyingi hubadilika kwa wakati na kwa mgao wa ufunguo; idadi isiyobadilika ya sambamba inaweza kupoteza uwezo wa kupitisha au kusababisha ukomo wa kasi mara kwa mara.

`auto_conc` huchunguza kikomo cha sambamba kwa kila sloti kwa kujitegemea kuanzia `1`, hurekebisha dirisha kwa ulaini kulingana na mwenendo wa ucheleweshaji wa byte ya kwanza na matokeo ya majibu, na hubadilisha na kutenga sloti wakati wa ukomo wa kasi au kushindwa kudumu.

## Matumizi

Kwa chaguo-msingi, Linux imewasha `hio/uring`. Baada ya programu kuwasha `hio/epoll` kwa wakati mmoja, ikiwa kernel au container zimezima `io_uring`, wakati wa kutosha utarudi kwa hiari hadi `epoll`. Ikiwa tumia `epoll` pekee, programu lazima izime sifa za chaguo-msingi za libreye hii na za `hio`, na iwasheshe `hio/epoll`.

```rust
//! Onyesho la upangaji ratiba wa sloti moja unaojibadilisha: pata lease, ripoti muda wa byte ya kwanza, shughulikia pozo la ukomo wa kasi na soma snapshot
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

  // Omba sloti ya kwanza inayopatikana kwa kipaumbele cha New
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Rudi muda hadi bye ya kwanza mara tu unapopokea data ya majibu ya kwanza yenye maana
    lease.on_first_byte(Duration::from_millis(120));
    // Simulia sloti hii kuzua ukomo wa kasi wa 429 na kupata muda uliopendekezwa wa pozo
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // Wakati wa kujaribu tena, ruka sloti zilizopozwa na panga mara moja kwenye sloti nyingine yenye afya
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

Endesha mfano:

```bash
cargo run -p auto_conc --example sim
```

## Kiolesura

### Hub

Kituo cha upangaji ratiba cha sambamba kinachojibadilisha cha sloti nyingi.

- `Hub::new(slot_cnt, max_conc)`: Huunda kipanga ratiba kwa vigezo vya chaguo-msingi, idadi maalum ya sloti na kikomo cha jumla cha sambamba
- `Hub::with_cfg(slot_cnt, cfg)`: Huunda kipanga ratiba kwa kutumia `Cfg` maalum
- `acquire(prio, avoid)`: Omba lease ya sloti inayopatikana kwa kipaumbele, ruka sloti zilizo kwenye `avoid`, na urudishe `Acquire`
- `snap()`: Hurudisha snapshot ya muhtasari wa jumla `HubSnap` (sambamba ya sasa, idadi ya mitiririko iliyoingia, dirisha la sasa na `cap`, kilele cha kihistoria, idadi ya kwenye foleni, idadi ya sloti zilizo hai, jumla ya tokeni)
- `slot_snap(slot)`: Hurudisha snapshot ya `SlotSnap` ya sloti iliyoainishwa

### Cfg na DEFAULT_MAX

Usanidi wa vigezo vya kipanga ratiba:

- `DEFAULT_MAX`: Kikomo cha jumla cha sambamba cha chaguo-msingi `4096` (sloti moja bado huanza kuchunguza kutoka `1`)
- `max_conc`: Kikomo cha jumla cha sambamba kwa ujumla
- `probe_step`: muda chini kabisa wa kupanua dirishwa wakati data imethibitishwa na hali nzuri (chaguo-msingi `1s`, kukiweka `0` kitanua dirishwa kwa ritmi tu ya kufika kwa bye ya kwanza)
- `base_cool` / `max_cool`: Muda wa msingi na kikomo cha pozo la ukomo wa kasi (chaguo-msingi `1s` hadi `30s`)
- `pace_gap`: Nafasi ya chini kati ya kutuma maombi mfululizo kwenye sloti moja (chaguo-msingi `25ms`)

### Acquire na Lease

- `Acquire::Lease(lease)`: kumbi ya nafasi iliyopatikwa; `slot()` inarudisha kiambishi cha nafasi, `on_first_byte(ttft)` inasonga msingi wa usugu mara data ya kwanza ya majibu inapopokewa na kufungua kupanua dirishwa kwa haraka, `settle(outcome)` inatafuta maombi haya na kurudisha taarifa ya kupumzika
- `Acquire::Exhausted`: Bado kuna sloti zilizo hai, lakini zote zimefunikwa na `avoid`
- `Acquire::AllDead`: Sloti zote zimezimwa kudumu (au idadi ya sloti ni `0`)

`Lease` inapotupwa kabla ya kuita `settle`, hurudisha mgao kiotomatiki kama `Outcome::Abort`.

### Outcome

Maoni ya ukamilishaji wa ombi:

- `Outcome::Ok { tok }`: Ombi limefanikiwa na jumla ya tokeni imeongezwa
- `Outcome::Congest { severity, retry_after, tok }`: Ukomo wa kasi, mzigo kupita kiasi au mtikisiko wa mtandao, huchochea kurudi nyuma kwa dirisha na pozo
- `Outcome::Abort`: Kughairi kwa ndani au kushindwa kusiko kwa msongamano, hurudisha sloti pekee bila kupunguza dirisha
- `Outcome::Dead { code }`: Uthibitishaji au mgao umeshindwa kudumu (k.m. HTTP 401–403), hutenga sloti hiyo kudumu

### Prio, Phase na SlotSet

- `Prio`: Vipaumbele vitatu vikali vya foleni ya maombi, kwa mpangilio `Retry` (jaribu tena), `Cont` (endelea na mizunguko mingi) na `New` (kazi mpya)
- `Phase`：Awamu ya msongamano wa sloti, ikijumuisha `Idle`, `Fast` (kuanza haraka), `Probe`, `Cruise`, `Cool`, `Recover` na `Dead`
- `SlotSet`: Bitmapa fupi inayorekodi sloti zilizojaribiwa katika ombi moja; sloti `<= 64` zote ziko ndani bila mgao wa heap

## Mfumo

- Kupanua kwa haraka kinachodhibitiwa na data: kila nafasi baada ya kutuma maombi ya kwanza kutoka hali ya `Idle` inaingia awamu `Fast`, ikianza kwa `1`, ikiwa na maombi mmoja tu wa karibuni ambao bado hawajashukuru data yenye maana; kuongeza `1` na kuruhusu uendeshaji unaofuata kunafanyika tu baada ya kupokea data ya kwanza ya majibu na muda tangu kupanua dirishwa ya zikuru ukifika angalau `probe_step` (chaguo-msingi sekunde `1`, inaweza kukiwekwa `0`), hadi ukusanyiko au hitilafu ya kwanza ilitokea
- Kupumzika kilichoanzishwa kwenye rivi: hitilafu yoyote ya wakati au ukusanyiko unaofuata wa awamu `Fast` inamaliza kupanua kwa haraka mara moja na kupumzika; hitilafu za uendeshaji wa kizazi kingimo zinapunguza dirishwa mara moja tu, kizuizi cha chini kimeanzishwa kwenye idadi ya maombi ya rivi yaliyoshukuru data ya kwanza ya majibu, kuzuia kupungua dirishwa kwa mzunguko mwingi
- Urejeleaji wa kipima kimoja: baada ya kupumzika kumaliza, inaingia awamu `Recover`, kuiruhusu maombi yasiyothibitishwa `1` tu ili kuthibitisha urejeleaji wa upande juu, ikishushukuru data ya kwanza ya majibu kisha kuingia `Cruise` kufungua dirishwa zote
- Foleni za O(1) za ngazi tatu na kipima muda kimoja: hutumia slab ya sloti na kiamsha kipima muda kimoja; Future inapoghairiwa au kutupwa kwa muda kuisha, huondolewa kwa O(1) bila uvujaji wa chinichini
