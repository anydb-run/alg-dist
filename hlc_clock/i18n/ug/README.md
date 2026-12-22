# hlc_clock

فىزىكىلىق سۈرۈلۈشنىڭ يۇقىرى چېكىنى تەكشۈرىدىغان مونوتون ئارىلاش لوگىكىلىق سائەت كۇتۇپخانىسى.

بىر يادرو ئىچىدە قۇلۇپسىز، قەتئىي مونوتون ۋاقىت بەلگىسى ھاسىل قىلىش ۋە تۈگۈنلەر ئارا سەۋەبىي بىرلەشتۈرۈش ئىقتىدارىنى تەمىنلەيدۇ. سىستېمىنىڭ تام سائىتى توختاپ قالغان ياكى ئارقىغا قايتۇرۇلغاندا، لوگىكىلىق ساناقچىغا تايىنىپ قىسمەن تەرتىپنىڭ ئۆسۈپ بېرىشىنى ساقلايدۇ؛ يىراقتىكى فىزىكىلىق ۋاقىت ئالدىن بەلگىلەنگەن سۈرۈلۈش چېكىدىن ئېشىپ كەتكەندە ياكى لوگىكىلىق ساناقچى تولۇپ كەتكەندە، يەرلىك ھالەتنى يېڭىلاشنى رەت قىلىدۇ.

## ئىشلىتىش مىسالى

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // تەقلىدىي تام سائىتىگە ئاساسلانغان ئارىلاش لوگىكىلىق سائەت ھاسىل قىلىش.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // سۈرۈلۈش چېكى دائىرىسىدىكى يىراقتىكى ۋاقىت بەلگىلىرىنى بىرلەشتۈرۈش ۋە لوگىكىلىق ساناقچىنى يىراقتىكىدىن ئېشىپ كېتىدىغان قىلىپ ئىلگىرى سۈرۈش.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // ئەڭ چوڭ سۈرۈلۈش چېكىدىن ئېشىپ كەتكەن يىراقتىكى ۋاقىت بەلگىلىرىنى رەت قىلىش ۋە يەرلىك ھالەتنى ئۆزگەرمەس ساقلاش.
  let too_far = HlcTs::new(2_000, 0);
  if let Err(HlcErr::ClockDriftExceeded {
    remote_ms,
    local_ms,
    max_drift_ms,
  }) = clock.observe(too_far)
  {
    println!(
      "drift rejected: remote={remote_ms}ms local={local_ms}ms limit={max_drift_ms}ms last={:?}",
      clock.last()
    );
  }

  // سىستېما تام سائىتىگە ئاساسلانغان سائەت ھاسىل قىلىش ۋە ئاساسىي HlcTs نى ئىلگىرى سۈرۈش.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## ئارايۈز چۈشەندۈرۈشى

- `HlcTs`: فىزىكىلىق مىللىسېكۇنت ۋە لوگىكىلىق ساناقچىدىن تەركىب تاپقان ئارىلاش لوگىكىلىق ۋاقىت بەلگىسى بولۇپ، `tick` ۋە `merge` نى قوللايدۇ.
- `WallClock`: Unix دەۋرىدىن ھېسابلانغان مىللىسېكۇنتلۇق تام سائىتى مەنبەسىنىڭ خاراكتېرى؛ ئىچكى سىستېما تام سائىتى `SysWallClock` ۋە سىناق ئۈچۈن `MockWallClock` نى ئۆز ئىچىگە ئالىدۇ.
- `HlcClock`: `max_drift_ms` سۈرۈلۈش تەكشۈرۈشىگە ئىگە بىر يادرولۇق ئارىلاش لوگىكىلىق سائەت بولۇپ، `system`، `new`، `now`، `observe`، `last` ۋە `max_drift_ms` نى تەمىنلەيدۇ.
- `DEFAULT_MAX_DRIFT_MS`: تۈگۈنلەر ئارىسىدىكى فىزىكىلىق سائەتلەرنىڭ كۆڭۈلگە ئېلىنىدىغان ئەڭ چوڭ سۈرۈلۈش مىللىسېكۇنت سانى.
- `HlcErr` ۋە `HlcResult`: سۈرۈلۈش چېكىدىن ئېشىپ كېتىش، لوگىكىلىق ساناقچىنىڭ تولۇپ كېتىشى ۋە قانۇنسىز سۈرۈلۈش چېكى قاتارلىق خاتا تۈرلەرنى قاپلايدۇ.

## تايانچلىق

- [thiserror](https://crates.io/crates/thiserror)
