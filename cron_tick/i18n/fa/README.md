# cron_tick

کتابخانه‌ای برای تحلیل عبارت‌های cron تقویمِ گریگوری (۵ فیلدی و ۶ فیلدی) و محاسبهٔ زمانِ شلیکِ بعدی، پیاده‌سازی‌شده به‌طورِ کامل در Rust.

مبتنی بر محاسباتِ دقیقِ تقویمیِ گریگوری و جستجوی ماسکِ بیتی، بدون وابستگی به کتابخانه‌های بیرونیِ زمانی یا مؤلفه‌های پایگاه‌داده. از ۵ فیلدِ استاندارد (دقیقه، ساعت، روز، ماه، هفته)، ۶ فیلد (ثانیه، دقیقه، ساعت، روز، ماه، هفته)، نام‌های جایگزینِ ماکرو (`@yearly`، `@annually`، `@monthly`، `@weekly`، `@daily`، `@midnight`، `@hourly`)، لیست، بازه، گام و جابه‌جاییِ مثبت/منفیِ منطقهٔ زمانی پشتیبانی می‌کند.

## نمونهٔ استفاده

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // تحلیل عبارتِ زمان‌بندیِ ۵ فیلدیِ روزهای کاری (از دوشنبه تا پنج‌شنبه 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (پنجشنبه).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // تحلیل عبارتِ ۶ فیلدیِ شامل فیلدِ ثانیه و نام‌های جایگزینِ ماکروِ استاندارد.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // برنامه‌ریزیِ ۲۹ فوریه در سالِ کبیسه: از 2024-02-29 با گذر ۴ سال به 2028-02-29.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // عبارت‌های نامعتبر و جابه‌جاییِ منطقهٔ زمانیِ خارج از بازه، خطای ساختاریافته برمی‌گرداند.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## شرحِ رابط

- `CronExpr::parse`： تحلیل عبارتِ cronِ ۵ فیلدی، ۶ فیلدی یا نامِ جایگزینِ ماکروِ استاندارد.
- `CronExpr::next_fire_sec`： بر اساس برچسبِ زمانیِ ثانیه‌ایِ Unix و جابه‌جاییِ منطقهٔ زمانی (`[-43200, 50400]` ثانیه)، برچسبِ زمانیِ اولین شلیکِ بعدیِ به‌طورِ سختِ بزرگ‌تر از زمانِ مرجع را محاسبه می‌کند.
- `Error` و `Result`： شامل خطای `InvalidExpr` (سینتیکِ نامعتبرِ عبارت یا خارج‌از-بازهٔ فیلد) و خطای `InvalidTz` (جابه‌جاییِ منطقهٔ زمانیِ خارج از بازه).

## وابستگی‌ها

- [thiserror](https://crates.io/crates/thiserror)
