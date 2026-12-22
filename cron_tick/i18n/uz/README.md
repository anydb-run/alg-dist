# cron_tick

Sof Rustda yozilgan 5 ta va 6 ta maydonli Grigoriy kalendar cron ifodalarini tahlil qilish va keyingi ishga tushish vaqtini hisoblash kutubxonasi.

Aniq Grigoriy kalendar arifmetikasi va bitli maska asosidagi qidiruvga tayanadi, tashqi vaqt kutubxonalari yoki ma’lumotlar bazasi komponentlariga bog‘liq emas. Standart 5 ta maydon (daqiqa, soat, kun, oy, hafta), 6 ta maydon (soniya, daqiqa, soat, kun, oy, hafta), makro-yetaknomalar (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), ro‘yxatlar, diapazonlar, qadam qiymatlari hamda musbat va manfiy vaqt zonasi og‘ishlarini qo‘llab-quvvatlaydi.

## Ishlatish misoli

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // 5 ta maydonli ish kunlari uchun vaqt ifodasini tahlil qilish (dushanbadan juma kunigacha soat 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (payshanba).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Saniyali 6 ta maydonli ifoda va standart makro-yetaknomalarni tahlil qilish.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // O‘tish yilining 29-fevrali uchun reja: 2024-02-29 dan 4 yil o‘tib 2028-02-29 ga o‘tish.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Nojo‘ya ifodalar va chegaradan tashqari vaqt zonalarida tuzilgan xatolar qaytariladi.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Interfeys tavsifi

- `CronExpr::parse`: 5 ta maydonli, 6 ta maydonli yoki standart makro-yetaknomali cron ifodasini tahlil qiladi.
- `CronExpr::next_fire_sec`: Asosiy Unix soniyaviy tamg‘asi va vaqt zonasi og‘ishiga (`[-43200, 50400]` soniya) qarab, asosiy vaqtdan qat’iy kattaroq keyingi ishga tushirish tamg‘asini hisoblaydi.
- `Error` va `Result`: Ifoda sintaksisi yoki maydonlar chegarasidan chiqish xatolari `InvalidExpr` hamda vaqt zonasi og‘ishi chegarasidan chiqish xatolari `InvalidTz`ni qamrab oladi.

## Bog‘liqliklar

- [thiserror](https://crates.io/crates/thiserror)
