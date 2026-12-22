# cron_tick

पूर्ण रूपमा Rust मा कार्यान्वयन गरिएको 5-फिल्ड र 6-फिल्ड ग्रेगोरियन क्यालेन्डर आधारित cron अभिव्यक्ति विश्लेषण तथा अर्को सक्रियण समय गणना लाइब्रेरी।

यो सटीक ग्रेगोरियन क्यालेन्डर गणना र बिट-मास्क खोजमा आधारित छ, जसले बाह्य समय लाइब्रेरी वा डेटाबेस घटकमा निर्भरता राख्दैन। यसले मानक 5-फिल्ड (मिनेट, घण्टा, दिन, महिना, हप्ता), 6-फिल्ड (सेकेन्ड, मिनेट, घण्टा, दिन, महिना, हप्ता), म्याक्रो विकल्पनामहरू (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), सूची, दायरा, चरण तथा धनात्मक र ऋणात्मक टाइमजोन स्थानान्तरणहरूलाई समर्थन गर्छ।

## प्रयोग उदाहरण

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // 5-फिल्ड कार्यदिवस समय अभिव्यक्ति विश्लेषण गर्नुहोस् (सोमबारदेखि शुक्रबारसम्म 09:30 बजे)।
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (बिहीबार)।
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // सेकेन्ड फिल्डसहितको 6-फिल्ड अभिव्यक्ति र मानक म्याक्रो विकल्पनाहरू विश्लेषण गर्नुहोस्।
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // अधिवर्षको फेब्रुअरी 29 मा योजना 2024-02-29 बाट 4 वर्षको अवधिमा उफ्रेर 2028-02-29 सम्म पुग्ने गरी सेट गरिएको छ।
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // अवैध अभिव्यक्ति र सीमाबाहिरका टाइमजोनहरू संरचित त्रुटि फर्काउँछन्।
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## इन्टरफेस विवरण

- `CronExpr::parse`: 5-फिल्ड, 6-फिल्ड वा मानक म्याक्रो विकल्पनाहरू भएका cron अभिव्यक्तिहरू विश्लेषण गर्छ।
- `CronExpr::next_fire_sec`: आधारभूत Unix सेकेन्ड-स्तरीय टाइमस्ट्याम्प र टाइमजोन स्थानान्तरण (`[-43200, 50400]` सेकेन्ड) का आधारमा आधार समयभन्दा ठीक ठूलो अर्को सक्रियण टाइमस्ट्याम्प गणना गर्छ।
- `Error` र `Result`: अभिव्यक्तिको सिंट्याक्स वा फिल्ड सीमा उल्लङ्घनसम्बन्धी त्रुटि `InvalidExpr` र टाइमजोन स्थानान्तरण सीमा उल्लङ्घनसम्बन्धी त्रुटि `InvalidTz` समेट्छन्।

## निर्भरताहरू

- [thiserror](https://crates.io/crates/thiserror)
