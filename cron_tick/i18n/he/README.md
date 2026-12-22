# cron_tick

ספריית Rust טהורה לפירוש ביטויי cron בקלנדר גרגוריאני בת 5 שדות ובת 6 שדות ולחישוב תוית-זמן ההפעלה הבאה.

מבוססת על אריתמטיקת קלנדר גרגוריאני מדויקת ופענוח mask-ביטים, ללא תלות בספריות זמן חיצוניות או רכיבי בסיס נתונים. תומכת ב־5 שדות סטנדרטיים (דקה, שעה, יום, חודש, יום בשבוע), 6 שדות (שנייה, דקה, שעה, יום, חודש, יום בשבוע), בני-מקרו סטנדרטיים (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), רשימות, טווחים, צעדים והזזות זונה חיוביות ושליליות.

## דוגמת שימוש

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // פירוש הבעת cron בת 5 שדות לימי עבודה (שני עד שישי, 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (יום ה').
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // פירוש הבעה בת 6 שדות הכוללת שדה שניות ובני-מקרו סטנדרטיים.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // תוכנית ל-29 בפברואר בשנת מעבר: קפיצה של 4 שנים מ־2024-02-29 אל 2028-02-29.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // ביטויים שגויים והזזות זונה חורגות מחזירים שגיאה מבנית.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## תיאור ממשק

- `CronExpr::parse`: פירוש ביטויי cron בת 5 שדות, בת 6 שדות או בני-מקרו סטנדרטיים.
- `CronExpr::next_fire_sec`: חישוב תוית-זמן ההפעלה הבאה הגדולה במובהק מזמן הבסיס, בהתאם לתוית Unix בשניות ולהזזת זונה (`[-43200, 50400]` שניות).
- `Error` ו-`Result`: מטפלים בשגיאת `InvalidExpr` לבגדל ביטוי או חריגה מגבול שדה, ובשגיאת `InvalidTz` לחריגה מגבול הזזת זונה.

## תלויות

- [thiserror](https://crates.io/crates/thiserror)
