# cron_tick

Təmamilə Rust-də reallaşdırılmış 5 və 6 sahəli Qriqorian təqvim cron ifadələrini təhlil və növbəti tetikləmə vaxtını hesablayan kitabxana.

Dəqiq Qriqorian təqvim aritmetikasına və bit maska axtarışına əsaslanan reallaşdırma; xarici zaman kitabxanalarından və verilənlər bazası komponentlərindən asılı deyil. Standart 5 sahə (dəqiqə, saat, gün, ay, həftə), 6 sahə (saniyə, dəqiqə, saat, gün, ay, həftə), makro ləqəblər (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), siyahılar, interval, addım və müsbət/mənfi saat qurşağı ofsetlərini dəstəkləyir.

## İstifadə nümunəsi

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // 5 sahəli iş günündə zamanlanmış ifadəni təhlil et (bazar ertəsindən cüməyədək 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (cümə axşamı).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Saniyə sahəsi olan 6 sahəli ifadəni və standart makro ləqəblərini təhlil et.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Kəsəf ildə 29 fevral planı 2024-02-29-dan 4 il sonra 2028-02-29-a keçir.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Qanunsuz ifadələr və sərhəddən kənara çıqqan saat qurşaqları strukturlaşdırılmış xəta qaytarır.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## İnterfeys təsviri

- `CronExpr::parse`: 5 sahəli, 6 sahəli və ya standart makro ləqəb cron ifadələrini təhlil edir.
- `CronExpr::next_fire_sec`: Əsas Unix saniyəlik zaman damğasına və saat qurşağı ofsetinə (`[-43200, 50400]` saniyə) əsasən, əsas zamandan qatı böyük olan növbəti tetikləmə zaman damğını hesablayır.
- `Error` və `Result`: İfadə sintaksis və ya sahə sərhədindən kənar xətası `InvalidExpr` ilə saat qurşağı ofset sərhədindən kənar xətası `InvalidTz`-i əhatə edir.

## Asılılıqlar

- [thiserror](https://crates.io/crates/thiserror)
