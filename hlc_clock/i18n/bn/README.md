# hlc_clock

ভৌত ড্রিফটের ঊর্ধ্বসীমা যাচাইযুক্ত একটি মনোটোনিক মিশ্র লজিক্যাল ক্লক লাইব্রেরি।

একক কোরের মধ্যে লক-বিহীন ও কঠোরভাবে মনোটোনিক টাইমস্ট্যাম্প তৈরি এবং ক্রস-নোড কজুয়াল মার্জের সুবিধা প্রদান করে। সিস্টেমের ওয়াল ক্লক স্থবির হয়ে গেলে বা পেছনে ফিরে গেলে লজিক্যাল কাউন্টারের সাহায্যে পার্শ্বক্রমিক বৃদ্ধি বজায় রাখে; আর দূরবর্তী নোডের ভৌত সময় পূর্বনির্ধারিত ড্রিফট থ্রেশহোল্ড ছাড়িয়ে গেলে বা লজিক্যাল কাউন্টার ওভারফ্লো হলে স্থানীয় স্টেট আপডেট প্রত্যাখ্যান করে।

## ব্যবহারের উদাহরণ

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // সিমুলেটেড ওয়াল ক্লকভিত্তিক মিশ্র লজিক্যাল ক্লক তৈরি করুন।
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // ড্রিফট থ্রেশহোল্ডের মধ্যে থাকা দূরবর্তী নোডের টাইমস্ট্যাম্প মার্জ করুন এবং লজিক্যাল কাউন্টারকে দূরবর্তী নোডের সময়ের চেয়ে এগিয়ে নিয়ে যান।
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // সর্বোচ্চ ড্রিফট থ্রেশহোল্ড ছাড়িয়ে যাওয়া দূরবর্তী নোডের টাইমস্ট্যাম্প প্রত্যাখ্যান করুন এবং স্থানীয় স্টেট অপরিবর্তিত রাখুন।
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

  // সিস্টেমের ওয়াল ক্লকভিত্তিক ক্লক তৈরি করুন এবং অধঃস্তন HlcTs-কে এগিয়ে নিয়ে যান।
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## ইন্টারফেস বিবরণ

- `HlcTs`: ভৌত মিলিসেকেন্ড ও লজিক্যাল কাউন্টার নিয়ে গঠিত মিশ্র লজিক্যাল টাইমস্ট্যাম্প; `tick` ও `merge` সমর্থন করে।
- `WallClock`: ইউনিক্স ইপোকের মিলিসেকেন্ডভিত্তিক ওয়াল ক্লকের উৎসের বৈশিষ্ট্য; এর মধ্যে সিস্টেমের ওয়াল ক্লক `SysWallClock` এবং পরীক্ষার জন্য `MockWallClock` রয়েছে।
- `HlcClock`: `max_drift_ms` ড্রিফট যাচাইসহ একক-কোরের মিশ্র লজিক্যাল ক্লক; `system`, `new`, `now`, `observe`, `last` এবং `max_drift_ms` প্রদান করে।
- `DEFAULT_MAX_DRIFT_MS`: নোডগুলোর মধ্যকার ভৌত ক্লকের ড্রিফটের জন্য অনুমোদিত ডিফল্ট সর্বোচ্চ মিলিসেকেন্ড।
- `HlcErr` ও `HlcResult`: ড্রিফট থ্রেশহোল্ড অতিক্রম, লজিক্যাল কাউন্টার ওভারফ্লো এবং অবৈধ ড্রিফট থ্রেশহোল্ডসহ বিভিন্ন ত্রুটির ধরন অন্তর্ভুক্ত করে।

## নির্ভরতা

- [thiserror](https://crates.io/crates/thiserror)
