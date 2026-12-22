# hlc_clock

ভৌত ড্ৰিফ্টৰ ঊৰ্ধ্বসীমা যাচাইযুক্ত এককালীন মিশ্ৰ লজিকেল ক্লক লাইব্ৰেৰী।

একক কোৰৰ ভিতৰত লক-মুক্ত, কঠোৰভাৱে এককালীন টাইমষ্টেম্প উৎপন্ন কৰা আৰু ন'ড-অন্তৰ্গত কাৰণসূত্ৰীয় মিলনৰ সামৰ্থ্য প্ৰদান কৰে। যেতিয়া ছিষ্টেমৰ ৱাল ক্লক স্থিৰ হৈ যায় বা পিছুৱাই যায়, তেতিয়া লজিকেল কাউণ্টাৰৰ সহায়ত অৰ্ধক্ৰমিক বৃদ্ধি বজাই ৰাখে; আৰু দূৰৱৰ্তী ভৌত সময় পূৰ্বনিৰ্ধাৰিত ড্ৰিফ্ট সীমা অতিক্ৰম কৰিলে বা লজিকেল কাউণ্টাৰ অভিয়াপ্ত হ'লে স্থানীয় স্টেট আপডেট কৰাটো প্ৰত্যাখ্যান কৰে।

## ব্যৱহাৰৰ উদাহৰণ

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // অনুকৰিত ৱাল ক্লকৰ ভিত্তিত মিশ্ৰ লজিকেল ক্লক সৃষ্টি কৰক।
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // ড্ৰিফ্ট সীমাৰ ভিতৰত থকা দূৰৱৰ্তী টাইমষ্টেম্পসমূহ মিলাওক, লজিকেল কাউণ্টাৰক দূৰৱৰ্তী সময়তকৈ আগুৱাই নিয়ক।
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // সৰ্বাধিক ড্ৰিফ্ট সীমা অতিক্ৰম কৰা দূৰৱৰ্তী টাইমষ্টেম্প প্ৰত্যাখ্যান কৰক, আৰু স্থানীয় স্টেট অৱিকৃত ৰাখক।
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

  // ছিষ্টেমৰ ৱাল ক্লকৰ ভিত্তিত ক্লক সৃষ্টি কৰি অধঃস্তৰ HlcTs আগুৱাই নিয়ক।
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## ইণ্টাৰফেইচৰ বিৱৰণ

- `HlcTs`: ভৌত মিলিছেকেণ্ড আৰু লজিকেল কাউণ্টাৰেৰে গঠিত মিশ্ৰ লজিকেল টাইমষ্টেম্প; `tick` আৰু `merge` সমৰ্থন কৰে।
- `WallClock`: Unix ইপকৰ মিলিছেকেণ্ড-ভিত্তিক ৱাল ক্লকৰ উৎসৰ বৈশিষ্ট্য; ইয়াত অন্তৰ্নিহিত ছিষ্টেম ৱাল ক্লক `SysWallClock` আৰু পৰীক্ষামূলক `MockWallClock` অন্তৰ্ভুক্ত।
- `HlcClock`: `max_drift_ms` ড্ৰিফ্ট যাচাইযুক্ত একক কোৰৰ মিশ্ৰ লজিকেল ক্লক; `system`, `new`, `now`, `observe`, `last` আৰু `max_drift_ms` প্ৰদান কৰে।
- `DEFAULT_MAX_DRIFT_MS`: ন'ডসমূহৰ মাজৰ ভৌত ক্লক ড্ৰিফ্টৰ বাবে অনুমোদিত ডিফল্ট সৰ্বাধিক মিলিছেকেণ্ড।
- `HlcErr` আৰু `HlcResult`: ড্ৰিফ্ট সীমা অতিক্ৰম, লজিকেল কাউণ্টাৰ অভিয়াপ্তি আৰু অবৈধ ড্ৰিফ্ট সীমা আদি ত্ৰুটিৰ প্ৰকাৰ অন্তৰ্ভুক্ত কৰে।

## নিৰ্ভৰশীলতাসমূহ

- [thiserror](https://crates.io/crates/thiserror)
