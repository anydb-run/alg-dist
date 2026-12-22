# cron_tick

کتێبخانەیەکی تەواو بە Rust دامەزراوە بۆ شیکردنەوەی دەربڕینەکانی cronی ڕۆژژمێری گریگۆری بە 5 و 6 مەیدان و هەژمارکردنی کاتی داهاتووی هەڵگیرساندن.

لەسەر بنەمای هەژمارکردنی وردی ڕۆژژمێری گریگۆری و بەدواداچوونی ماسکی بیت دامەزراوە، پێویستی بە کتێبخانەی کاتی دەرەکی یان پێکهاتەی داتابەس نییە. پشتگیری لە 5 مەیدانی ستاندارد (خولەک، کاتژمێر، ڕۆژ، مانگ، هەفتە)، 6 مەیدان (چرکە، خولەک، کاتژمێر، ڕۆژ، مانگ، هەفتە)، ناوی ماکرۆ (`@yearly`، `@annually`، `@monthly`، `@weekly`، `@daily`، `@midnight`، `@hourly`)، لیست، مەودا، هەنگاو و لادانی ناوچەی کاتی ئەرێنی و نەرێنی دەکات.

## نموونەی بەکارهێنان

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // شیکردنەوەی دەربڕینی 5 مەیدانی ڕۆژانی کار (لە دووشەممە تا هەینی کاتژمێر 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (پێنجشەممە).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // شیکردنەوەی دەربڕینی 6 مەیدانی لەگەڵ مەیدانی چرکە و ناوی ماکرۆی ستاندارد.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // پلانێکی 29ی شوباتی ساڵی پڕ کە لە 2024-02-29ەوە بە 4 ساڵ دەڕوات بۆ 2028-02-29.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // دەربڕینی نادروست و لادانی ناوچەی کات لە سنووردا هەڵەی پێکهاتەدار دەگەڕێنەوە.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## ڕوونکردنەوەی ڕووکار

- `CronExpr::parse`：دەربڕینی cronی 5 مەیدانی، 6 مەیدانی یان ناوی ماکرۆی ستاندارد دەشکێنێتەوە.
- `CronExpr::next_fire_sec`：بە پشتبەستن بە تێمپۆستێکی بنەڕەتیی Unix بە چرکە و لادانی ناوچەی کات (`[-43200, 50400]` چرکە)، تێمپۆستێکی داهاتووی هەڵگیرساندن کە بە تەواوی گەورەتر لە کاتی بنەڕەتییە هەژمار دەکات.
- `Error` و `Result`：هەڵەکانی ڕستەی دەربڕین یان دەرچوونی مەیدانەکان لە سنوور `InvalidExpr` و هەڵەی دەرچوونی لادانی ناوچەی کات لە سنوور `InvalidTz` لەخۆ دەگرن.

## پشتبەستنەکان

- [thiserror](https://crates.io/crates/thiserror)
