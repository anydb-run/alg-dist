# cron_tick

مكتبة بلغة Rust الخالصة لتحليل صيغ cron من 5 و6 حقول وفق التقويم الغريغوري وحساب وقت التشغيل التالي.

تُعتمد في التنفيذ على حسابات تقويم غريغوري دقيقة واسترجاع بقناع بت، دون أي اعتماد على مكتبات وقت أو مكوّنات قواعد بيانات خارجية. تدعم الصيغة القياسية من 5 حقول (دقائق، ساعات، أيام، أشهر، أيام أسبوع)، و6 حقول (ثوانٍ، دقائق، ساعات، أيام، أشهر، أيام أسبوع)، وأسماء الماكرو (‎`@yearly`، `@annually`، `@monthly`، `@weekly`، `@daily`، `@midnight`، `@hourly`)، والقوائم، والفاصلات، والخطوات، والإزاحات الزمنية الموجبة والسالبة.

## مثال استخدام

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // تحليل صيغة cron من 5 حقول ليوم عمل (الاثنين إلى الجمعة 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (الخميس).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // تحليل صيغة من 6 حقول تتضمن حقل الثواني وأسماء الماكرو القياسية.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // المجدول في 29 فبراير (السنة الكبيسة) ينتقل من 2024-02-29 بفاصل 4 سنوات إلى 2028-02-29.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // تعيد الصيغ غير الصالحة ومناطق الزمنية خارج الحدود أخطاءً مهيكلة.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## وصف الواجهة

- `CronExpr::parse`：تحليل صيغة cron من 5 أو 6 حقول أو اسم ماكرو قياسي.
- `CronExpr::next_fire_sec`：حساب طابع وقت التشغيل التالي (أعلى بصرامة من الوقت المرجعي) بناءً على طابع الوقت المرجعي بالثواني بصيغة Unix والإزاحة الزمنية (‎`[-43200, 50400]` ثانية).
- `Error` و`Result`：تشمل خطأ الصيغة أو تجاوز الحقول `InvalidExpr` وخطأ تجاوز الإزاحة الزمنية `InvalidTz`.

## الاعتماديات

- [thiserror](https://crates.io/crates/thiserror)
