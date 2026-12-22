# cron_tick

Бібліотека для розбору 5- та 6-польових виразів cron за григоріанським календарем і обчислення часу наступного запуску, реалізована чистою Rust.

Реалізовано на основі точних обчислень григоріанського календаря та пошуку за бітовими масками, без залежностей від зовнішніх бібліотек часу й компонентів баз даних. Підтримує стандартні 5 полів (хвилини, години, день, місяць, тиждень), 6 полів (секунди, хвилини, години, день, місяць, тиждень), макроси-псевдоніми (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), списки, діапазони, кроки та додатні й від’ємні часові зсуви.

## Приклад використання

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Розбір 5-польового виразу для робочих днів (з понеділка по п’ятницю о 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (четвер).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Розбір 6-польового виразу з секундами та стандартних макросів-псевдонімів.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Планове переведення з 29 лютого високосного року: з 2024-02-29 на 2028-02-29 із пропуском 4 років.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Неправильні вирази та часові зсуви за межами допустимого діапазону повертають структуровані помилки.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Опис інтерфейсу

- `CronExpr::parse`: розбирає 5-польові, 6-польові вирази cron або стандартні макроси-псевдоніми.
- `CronExpr::next_fire_sec`: обчислює наступний часовий позначник запуску, строго більший за базовий, на основі базового Unix-часового позначника в секундах і часового зсуву (діапазон `[-43200, 50400]` секунд).
- `Error` і `Result`: охоплюють помилки синтаксису виразу або виходу полів за межі `InvalidExpr`, а також помилки виходу часового зсуву за межі `InvalidTz`.

## Залежності

- [thiserror](https://crates.io/crates/thiserror)
