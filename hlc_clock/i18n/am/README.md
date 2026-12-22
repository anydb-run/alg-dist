# hlc_clock

የፊዚካዊ መንሸራተት የላይኛውን ወሰን የሚያረጋግጥ ሞኖቶኒክ የተደባለቀ ሎጂካዊ ሰዓት ላይብረሪ።

በአንድ ኮር ውስጥ ላክ የሌለው፣ ጥብቅ ሞኖቶኒክ የጊዜ ማኅተም ማመንጨት እና በኖዶች መካከል የሚደረግ ካውዛል ውህደት ችሎታን ይሰጣል። የስርዓቱ የግድግዳ ሰዓት ሲቆም ወይም ወደ ኋላ ሲመለስ፣ በሎጂካዊ ቆጣሪው ተመርኩዞ የከፊል ቅደም ተከተል እንዲጨምር ያደርጋል፤ የሩቅ ፊዚካዊ ጊዜ ቀድሞ ከተወሰነው የመንሸራተት ደረት በላይ ሲሆን ወይም የሎጂካዊ ቆጣሪው ሲሞላ ደግሞ የአካባቢውን ሁኔታ ማዘመን ይከለክላል።

## የአጠቃቀም ምሳሌ

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // በማስመሰያ የግድግዳ ሰዓት ላይ የተመሠረተ የተደባለቀ ሎጂካዊ ሰዓት ይፍጠሩ።
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // በመንሸራተት ደረቱ ውስጥ ያሉ የሩቅ ጊዜ ማኅተሞችን ያዋህዱ፤ ሎጂካዊ ቆጣሪው ከሩቅ ጊዜ በላይ እንዲገፋ ያድርጉ።
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // ከከፍተኛው የመንሸራተት ደረት በላይ የሆኑ የሩቅ ጊዜ ማኅተሞችን ውድቅ ያድርጉ፤ የአካባቢው ሁኔታም ሳይለወጥ ይቆያል።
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

  // በስርዓቱ የግድግዳ ሰዓት ላይ የተመሠረተ ሰዓት ይፍጠሩ እና የመሠረቱን HlcTs ወደፊት ያራምዱ።
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## የመገናኛ መግለጫ

- `HlcTs`፦ በፊዚካዊ ሚሊሰከንድ እና በሎጂካዊ ቆጣሪ የተዋቀረ የተደባለቀ ሎጂካዊ የጊዜ ማኅተም ሲሆን፣ `tick` እና `merge`ን ይደግፋል።
- `WallClock`፦ የUnix ኤራ ሚሊሰከንድ የግድግዳ ሰዓት ምንጭ ባህሪ ሲሆን፣ በውስጡ የስርዓት የግድግዳ ሰዓት `SysWallClock` እና ለሙከራ የሚውል `MockWallClock` ያካትታል።
- `HlcClock`፦ `max_drift_ms` የመንሸራተት ማረጋገጫ ያለው በአንድ ኮር የሚሠራ የተደባለቀ ሎጂካዊ ሰዓት ሲሆን፣ `system`፣ `new`፣ `now`፣ `observe`፣ `last` እና `max_drift_ms`ን ይሰጣል።
- `DEFAULT_MAX_DRIFT_MS`፦ በኖዶች መካከል የሚፈቀደው መደበኛ ከፍተኛ የፊዚካዊ ሰዓት መንሸራተት በሚሊሰከንድ የተቆጠረ ብዛት።
- `HlcErr` እና `HlcResult`፦ የመንሸራተት ወሰን መብለጥ፣ የሎጂካዊ ቆጣሪ መሙላት እና ሕጋዊ ያልሆነ የመንሸራተት ደረት እንደነዚህ ያሉ የስህተት ዓይነቶችን ይሸፍናሉ።

## ጥገኝነቶች

- [thiserror](https://crates.io/crates/thiserror)
