# cron_tick

पूर्ण Rust-मध्ये अमलबजावणी असलेली 5-फील्ड आणि 6-फील्ड ग्रिगोरियन्ह कॅलेंडर cron सूत्रांचे विश्लेषण आणि पुढील ट्रिगर वेळेची गणना करणारी लायब्ररी.

सूक्ष्म ग्रिगोरियन्ह कॅलेंडर arithmetik आणि bit mask शोध यांच्या आधारे अमलबजावणी; बाह्य वेळ लायब्ररी आणि डेटाबेस घटकांवर अवलंबून नाही. मानकीत 5 फील्ड (मिनिटे, तास, दिवस, महिना, आठवडा), 6 फील्ड (सेकंद, मिनिटे, तास, दिवस, महिना, आठवडा), macro alias (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), यादी, श्रेणी, step आणि धन-ऋण वेळबelt offset यांचा आधार.

## वापर उदाहरणे

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // 5-फील्ड कार्यदिवस नियोजन सूत्र (सोमवार ते शुक्रवार 09:30) विश्लेषण.
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (गुरुवार).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // सेकंद फील्ड असलेले 6-फील्ड सूत्र आणि मानकीत macro alias विश्लेषण.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // लीपापुष वर्षातील 29 फेब्रुवारीची योजना 2024-02-29 पासून 4 वर्षांवरून 2028-02-29 कडे झेलते.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // अमान्य सूत्र आणि सीमाबाहेर वेळबelt संरचित त्रुटी परतते.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## इंटरफेस वर्णन

- `CronExpr::parse`: 5-फील्ड, 6-फील्ड किंवा मानकीत macro alias cron सूत्रांचे विश्लेषण.
- `CronExpr::next_fire_sec`: मुळाव्या Unix सेकंड-स्तरीय timestamp आणि वेळबelt offset (`[-43200, 50400]` सेकंद) नुसार, मुळाव्या वेळेपेक्षा कडकपणे जास्त पुढील ट्रिगर timestamp गणना.
- `Error` आणि `Result`: सूत्र syntax किंवा फील्ड सीमाबाहेर त्रुटी `InvalidExpr` आणि वेळबelt offset सीमाबाहेर त्रुटी `InvalidTz` समाविष्ट.

## अवलंबन

- [thiserror](https://crates.io/crates/thiserror)
