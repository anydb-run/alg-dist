# cron_tick

शुद्ध Rust में बना 5-फील्ड और 6-फील्ड ग्रेगोरियन कैलेंडर cron व्यंजक विश्लेषण तथा अगली ट्रिगर समय गणना लाइब्रेरी।

सटीक ग्रेगोरियन कैलेंडर अंकगणित और बिटमास्क रिट्रिवल पर आधारित, बाह्य समय लाइब्रेरी और डेटाबेस घटकों पर निर्भर नहीं करता है। मानक 5 फील्ड (मिनट, घंटा, दिन, महीना, सप्ताह), 6 फील्ड (सेकंड, मिनट, घंटा, दिन, महीना, सप्ताह), मैक्रो एलियास (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), सूची, दायरा, चाल और धनात्मक/ऋणात्मक टाइमज़ोन ऑफ़सेट का समर्थन करता है।

## उपयोग उदाहरण

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // 5-फील्ड कार्यदिवस नियोजित व्यंजक का विश्लेषण (सोमवार से शुक्रवार 09:30)।
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (गुरुवार)।
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // सेकंड फील्ड वाले 6-फील्ड व्यंजक तथा मानक मैक्रो एलियास का विश्लेषण।
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // लीप वर्ष में 29 फरवरी की योजना 2024-02-29 से 4 वर्षों में कूदकर 2028-02-29 तक जाती है।
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // अमान्य व्यंजक और सीमा से बाहर टाइमज़ोन संरचित त्रुटि लौटाते हैं।
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## इंटरफ़ेस विवरण

- `CronExpr::parse`: 5-फील्ड, 6-फील्ड या मानक मैक्रो एलियास cron व्यंजक का विश्लेषण करता है।
- `CronExpr::next_fire_sec`: सन्दर्भ Unix सेकंड-लेवल टाइमस्टैम्प और टाइमज़ोन ऑफ़सेट (`[-43200, 50400]` सेकंड) के आधार पर, सन्दर्भ समय से कठोर रूप से बड़ी अगली ट्रिगर टाइमस्टैम्प की गणना करता है।
- `Error` और `Result`: व्यंजक व्याकरण या फ़ील्ड सीमा-अतिरंजित त्रुटि `InvalidExpr` तथा टाइमज़ोन ऑफ़सेट सीमा-अतिरंजित त्रुटि `InvalidTz` को शामिल करते हैं।

## निर्भरताएँ

- [thiserror](https://crates.io/crates/thiserror)
