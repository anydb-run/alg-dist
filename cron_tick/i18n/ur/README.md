# cron_tick

خالص Rust میں نافذ کردہ لائبریری جو 5 فیلڈ اور 6 فیلڈ گریگورین کیلنڈر cron اظہارات کا تجزیہ اور اگلے ٹرگر وقت کی نشاندہی کرتی ہے۔

یہ عمل درست گریگورین کیلنڈر حساب اور بٹ ماسک تلاش پر مبنی ہے، اور کسی خارجی وقت کی لائبریری یا ڈیٹا بیس جزو پر انحصار نہیں کرتا۔ معیاری 5 فیلڈ (منٹ، گھنٹہ، دن، مہینہ، ہفتہ)، 6 فیلڈ (سیکنڈ، منٹ، گھنٹہ، دن، مہینہ، ہفتہ)، مائیکرو اَلیاس (`@yearly`، `@annually`، `@monthly`، `@weekly`، `@daily`، `@midnight`، `@hourly`)، فہرست، دائرہ، قدم اور مثبت/منفی ٹائم زون آف سیٹ کی حمایت کرتا ہے۔

## استعمال کے نمونے

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // 5 فیلڈ ورکنگ ڈے شیڈول اظہار کا تجزیہ (پیر تا جمعہ 09:30)۔
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (جمعرات)۔
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // سیکنڈ فیلڈ والے 6 فیلڈ اظہار اور معیاری مائیکرو اَلیاس کا تجزیہ۔
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // لیپ سال 29 فروری کا شیڈول 2024-02-29 سے 4 سال پرانی کر کے 2028-02-29 پر منتقل ہوتا ہے۔
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // غیر قانونی اظہارات اور دائرے سے باہر ٹائم زون ڈھل کر ساختی خطا واپس کرتے ہیں۔
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## انٹرفیس کی وضاحت

- `CronExpr::parse`: 5 فیلڈ، 6 فیلڈ یا معیاری مائیکرو اَلیاس cron اظہارات کا تجزیہ۔
- `CronExpr::next_fire_sec`: بنیادی Unix سیکنڈ درجہ وقت ٹیمپ اور ٹائم زون آف سیٹ (`[-43200, 50400]` سیکنڈ) کی بنیاد پر، بنیادی وقت سے سختی سے زیادہ اگلے ٹرگر وقت ٹیمپ کا حساب۔
- `Error` اور `Result`: اظہار کی نحو یا فیلڈ دائرے سے باہر کی خطا `InvalidExpr` اور ٹائم زون آف سیٹ دائرے سے باہر کی خطا `InvalidTz` کو شامل کرتے ہیں۔

## انحصارات

- [thiserror](https://crates.io/crates/thiserror)
