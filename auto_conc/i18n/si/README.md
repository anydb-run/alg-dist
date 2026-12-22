# auto_conc

බහු ඉන්ටර්ෆේස්, බහු ටෝකන් සමාන්තර කතක සඳහා අභිබොගී සමාන්තර සැලසුම්කරු, [hio](https://docs.rs/hio) single-core async runtime මත ක්‍රියාත්මක වේ.

ඉහළ සේවයේ සැබෑ සීමා අගයන් බොහෝ විට කාලය සහ පූර්ණ ගාස්තුව සමඟ ඝාතීය වෙනස් වේ; නිශ්චල සමපාර්ශ්විකතා සංඛ්‍යාවක් ඵලදාවක් හෝ නිතර සීමා උල්ලංඝනයක් උඩුපෙළයි.

`auto_conc` සෑම ස්ලොට් එකකටම ස්වාධීනව `1` වලින් සමපාර්ශ්වික උපරිමය ගවේෂණය කරයි; පළමු අකාරයේ ප්‍රමාද ව්‍යාප්තය සහ ප්‍රතිචාර ප්‍රතිචාරය අනුව කවය සුමානු ලෙස වෙනස් කරන අතර, සීමා හෝ ස්ථාවර අසමත්තාවයකදී ස්ලොට් වෙනස් කර අවලංගු කරයි.

## භාවිතය

Linux විසින් සාමාන්‍යයෙන් `hio/uring` සක්‍රිය කරයි. යෙදුමක් `hio/epoll` ද සක්‍රිය කළ පසු, කෝර් එක හෝ කොන්ටේනරය `io_uring` අක්‍රිය කළහොත්, ක්‍රියාකාරී අවධියේදී එය ස්වයංක්‍රීයව `epoll` වෙත පසුබසී. `epoll` පමණක් භාවිත කරන විට, යෙදුම මෙම පුස්තකාලයේ සහ `hio` හි සාමාන්‍ය ලක්ෂණ අක්‍රිය කර, `hio/epoll` සක්‍රිය කළ යුතුය.

```rust
//! නිලම්බ තනි-ස්ලොට් සැලසුම් පෙන්වීම: ලීස් ලබා ගැනීම, පළමු බයිට් ප්‍රමාදය වාර්තා කිරීම, සීමා ශීතකරණය සහ ආලේඛනය කියවීම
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

  // New ප්‍රමුක්කතාවයෙන් මුල්ම භාවිතයට හිමි ස්ලොට් එකට ඉල්ලීම
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // ප්‍රථම වලංගු ප්‍රතිචාර දත්ත ලැබුණු විට TTFT ඉක්මනින් වාර්තා කරයි
    lease.on_first_byte(Duration::from_millis(120));
    // මෙම ස්ලොට් 429 සීමා උල්ලංඝනයක් උඩුපෙළයි යන කල්පනා සහ ශීතකරණ උපදේශිත අවමතාව ලබා ගන්න
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // පුනරාවර්තනයේදී ශීතකරණ ස්ලොට් වැට්හරවා, ව්‍යාජ ස්ලොට් එකකට ප්‍රමාදයෙන් සැලසුම් කරන්න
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

ධාවන උදාහරණ:

```bash
cargo run -p auto_conc --example sim
```

## අතුරුමුහුණත

### Hub

බහු-ස්ලොට් නිලම්බ සමපාර්ශ්වික සැලසුම් මධ්‍යස්ථානය.

- `Hub::new(slot_cnt, max_conc)`: ප්‍රතිසක්ෂාත පරාමිතීන්, නිර්දිෂ්ට ස්ලොට් සංඛ්‍යාව සහ පූර්ණ සමපාර්ශ්වික උපරිමය සමඟ සැලසුම්කරු නිර්මාණය
- `Hub::with_cfg(slot_cnt, cfg)`: පුළුල් `Cfg` සමඟ සැලසුම්කරු නිර්මාණය
- `acquire(prio, avoid)`: ප්‍රමුක්කතාවය අනුව භාවිතයට හිමි ස්ලොට් ලීස් ඉල්ලයි, `avoid` හි ස්ලොට් වැට්හරවා, `Acquire` ආපසු ලබා දේ
- `snap()`: පූර්ණ එකතුව ආලේඛනය `HubSnap` ආපසු ලබා දේ (වර්තමාන සමපාර්ශ්විකතාව, ආරම්භ වූ ප්‍රවාහ සංඛ්‍යාව, වර්තමාන කවය සහ `cap`, ඓතිහාසික උපරිමය, පෙළ සංඛ්‍යාව, ජීවත් ස්ලොට් සංඛ්‍යාව, එකතුවූ ටෝකන් සංඛ්‍යාව)
- `slot_snap(slot)`: නිශ්චිත ස්ලොට් එකේ `SlotSnap` ආලේඛනය ආපසු ලබා දේ

### Cfg සහ DEFAULT_MAX

සැලසුම්කරු පරාමිති ව්‍යුහ:

- `DEFAULT_MAX`: පූර්ණ සමපාර්ශ්වික උපරිමය `4096` (තනි ස්ලොට් තවම `1` වලින් ගවේෂණය ආරම්භ කරයි)
- `max_conc`: පූර්ණ සමපාර්ශ්වික මුළු උපරිමය
- `probe_step`：දත්ත සත්‍යාපිත වී සෞඛ්‍ය තත්ත්වයේ පවතින විට අවම කවුන්ඩ් විවර්තන අතරතුව (පෙරික්ෂාකාලීන `1s`, `0` ලෙස සකසා නම් ප්‍රථම බයිට පැමිණීමේ වේගයට අනුව පමණක් විවර්තනය සිදු වේ)
- `base_cool` / `max_cool`: සීමා ශීතකරණ මූලික සහ උපරිම කාලය (පූර්ණ `1s` සිට `30s` දක්වා)
- `pace_gap`: එකම ස්ලොට් එකේදී අනුක්‍රමික ලිපි ප්‍රේෂණයේ කුඩාම අවකාශය (පූර්ණ `25ms`)

### Acquire සහ Lease

- `Acquire::Lease(lease)`：ලබාගත් ස්ලොට් lease ； `slot()` ස්ලොට් index මුද්‍රණය කරයි ， `on_first_byte(ttft)` ප්‍රථම ප්‍රතිචාර දත්ත ලැබුණු විට latency baseline සුවිශේෂී කර rapid-startup විවර්තනය නිදහස් කරයි ， `settle(outcome)` මෙම ඉල්ලීම settle කර cooldown උපදෙස ලබා දෙයි
- `Acquire::Exhausted`: ජීවත් ස්ලොට් තවමත් ඇත, නමුත් සියල්ලම `avoid` වලින් ආවර්ණය වී ඇත
- `Acquire::AllDead`: සියලු ස්ලොට් ස්ථාවරව අත්හැර ඇත (හෝ ස්ලොට් සංඛ්‍යාව `0`)

`Lease` `settle` ඉල්ලා සිටියදී නැති කළ විට ස්වයංක්‍රීයව `Outcome::Abort` ලෙස ආපසු ලබා දේ.

### Outcome

ඉල්ලීම අවසාන ප්‍රතිචාර:

- `Outcome::Ok { tok }`: ඉල්ලීම සාර්ථක වූ සහ එකතුවූ ටෝකන් සංඛ්‍යාව
- `Outcome::Congest { severity, retry_after, tok }`: සීමා, අධි බර හෝ ජාල චලනය, කවය පුරුණු දීම සහ ශීතකරණය උඩුපෙළයි
- `Outcome::Abort`: ස්ථානීය අවලංගු හෝ අනෙක් අසමත්තාවය, ස්ලොට් ආපසු ලබා දීම පමණක් කවය අඩු නොකරයි
- `Outcome::Dead { code }`: ප්‍රමාණය හෝ ආසුරුකරණය ස්ථාවරව අවලංගු වීම (HTTP 401–403 වැනි), මෙම ස්ලොට් ස්ථාවරව වෙන් කරයි

### Prio, Phase සහ SlotSet

- `Prio`: ඉල්ලීම් පෙළ ත්‍රිත්ව දැඩි ප්‍රමුක්කතා ක්‍රමය, අනුක්‍රමයෙන් `Retry` (පුනරාවර්තනය), `Cont` (බහු-වරක් අරඹීම) සහ `New` (නව කාර්යය)
- `Phase`：ස්ලොට් තදබද අවස්ථා, ඒවාට `Idle`, `Fast` (වේගවත් ආරම්භය), `Probe`, `Cruise`, `Cool`, `Recover` සහ `Dead` ඇතුළත් වේ
- `SlotSet`: තනි ඉල්ලීමේ උත්සාහ කර ස්ලොට් වලට අදීර්ණ බිට්මැප්, `<= 64` ස්ලොට් සියල්ල ආන්තරික ලෙස ස්කන්ධ අවස්ථා නැත

## යාන්ත්‍රණය

- දත්ත-ප්‍රේරිත rapid-startup：සෑම ස්ලොට් එකක්ම `Idle` සිට ප්‍රථම ඉල්ලීම යවන විට `Fast` අදියරට ඇතුළත් වේ ， `1` සිට අරඹී ， එකවර valid දත්ත ලැබුණු නොමැති in-flight ඉල්ලීමක් `1` ක් පමණක් රඳවා ගත හැක ； ප්‍රථම ප්‍රතිචාර දත්ත ලැබී පසු විවර්තනය සිදු වූ තැන් සිට `probe_step` (පෙරික්ෂාකාලීන `1` second, `0` ලෙස සකසා හැක) ට අඩු නොවන විට පමණක් `1` එකතු කර ඊළඟ concurrency නිදහස් කරයි ， ප්‍රථම congestion හෝ දෝෂයක් දක්නා තෙක්
- in-stream anchor backoff：`Fast` අදියරේ ඕනෑම transient දෝෂයක් හෝ පසුව congestion දක්නා විට rapid-startup ක්ෂණිකව අවසන් කර backoff කරයි ； එකම epoch concurrency දෝෂ නිසා window වරක් පමණක් අඩු කරයි ， lower bound valid ප්‍රතිචාර දත්ත ලැබුණු in-flight ඉල්ලීම් ගණනට ලඟතීප කරයි ， අනුපිපිලි avalanche window shrinkage වැළැක්වීමට
- single-shot probe recovery：cooldown අවසානයෙන් පසු `Recover` අදියරට ඇතුළත් වී ， upstream recovery තහවුරු කිරීම සඳහා unconfirmed ඉල්ලීමක් `1` ක් පමණක් නිදහස් කරයි ， ප්‍රථම ප්‍රතිචාර දත්ත ලැබුණු පසු `Cruise` අදියරට මාරු වී සම්පූර්ණ window unlock කරයි
- ත්‍රිත්ව O(1) පෙළ සහ තනි ටයිමර්: ස්ලොට් slab සහ තනි වේගනා ටයිමර් භාවිතා කරයි, කාර්ය අවලංගු හෝ අධිකාල අමාරුවක Future ඉවත් කිරීමේදී O(1) ඉවත් කිරීම, පසුබින අවශෝෂණයක් නැත
