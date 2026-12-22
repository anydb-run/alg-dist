# hlc_clock

کتێبخانەی کاتژمێری لۆجیکی تێکەڵ و یەکئاڕاستە، بە پشکنینی سنووری سەرەوەی لادانی فیزیکی.

لەناو یەک ناوکدا توانای دروستکردنی تۆماری کاتی بێ‌قوفڵ و بە تەواوی یەکئاڕاستە، هەروەها یەکخستنی هۆکاریی نێوان گرێکان دابین دەکات. کاتێک کاتژمێری دیاریکراوی سیستەم ڕادەوەستێت یان بۆ دواوە دەگەڕێتەوە، بە پشتبەستن بە ژمێرەری لۆجیکی ڕیزبەندیی نیمچەپێوانەیی پێداچوونەوە دەپارێزێت؛ هەروەها کاتێک کاتی فیزیکی دوورەوە لە سنووری لادانی پێشوەختە دیاریکراو تێدەپەڕێت یان ژمێرەری لۆجیکی پڕ دەبێت، نوێکردنەوەی دۆخی ناوخۆ ڕەت دەکرێتەوە.

## نموونەی بەکارهێنان

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // کاتژمێرێکی لۆجیکی تێکەڵ دروست بکە کە پشت بە کاتژمێری دیاریکراوی هاوشێوەکراو دەبەستێت.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // تۆمارە کاتیە دوورەوەکانی ناو سنووری لادان یەک بخەوە؛ ژمێرەری لۆجیکی بۆ پێشەوەی کاتی دوورەوە پێش دەبەخترێت.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // تۆمارە کاتیە دوورەوەکانی لە سنووری زۆرترین لادان تێپەڕین ڕەت بکەرەوە و دۆخی ناوخۆ بێگۆڕ دەمێنێتەوە.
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

  // کاتژمێرێک پشت بە کاتژمێری دیاریکراوی سیستەم دروست بکە و HlcTsـی ژێرخانەکە بۆ پێشەوە ببە.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## ڕوونکردنەوەی ڕووکارەکان

- `HlcTs`: تۆماری کاتی لۆجیکی تێکەڵ کە لە میلی‌چرکەی فیزیکی و ژمێرەری لۆجیکی پێک دێت، کە پشتگیری لە `tick` و `merge` دەکات.
- `WallClock`: تایبەتمەندیی سەرچاوەی کاتژمێری دیاریکراوی میلی‌چرکەی سەردەمی Unix؛ `SysWallClock`ـی ناوخۆیی بۆ کاتژمێری دیاریکراوی سیستەم و `MockWallClock`ـی تاقیکردنەوەی لەخۆ دەگرێت.
- `HlcClock`: کاتژمێرێکی لۆجیکی تێکەڵی یەک‌ناوکی بە پشکنینی لادانی `max_drift_ms`، کە `system`، `new`، `now`، `observe`، `last` و `max_drift_ms` دابین دەکات.
- `DEFAULT_MAX_DRIFT_MS`: زۆرترین بڕی پێشوەختەی ڕێگەپێدراو بۆ لادانی کاتژمێری فیزیکی نێوان گرێکان بە میلی‌چرکە.
- `HlcErr` و `HlcResult`: جۆرە هەڵەکانی تێپەڕاندنی سنووری لادان، پڕبوونی ژمێرەری لۆجیکی و سنووری لادانی نادروست لەخۆ دەگرن.

## پشتبەستنەکان

- [thiserror](https://crates.io/crates/thiserror)
