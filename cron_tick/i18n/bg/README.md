# cron_tick

Библиотека, реализирана изцяло на Rust, за разчитане на 5- и 6-полеви изрази на Грегорианския календар за cron и изчисляване на следващото време за задействане.

Базирана е на прецизна календарна аритметика на Грегорианския календар и търсене чрез битови маски, без зависимост от външни библиотеки за време или компоненти на бази данни. Поддържа стандартни 5 полета (минута, час, ден, месец, ден от седмицата), 6 полета (секунда, минута, час, ден, месец, ден от седмицата), макросиноними (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), списъци, диапазони, стъпки и положителни или отрицателни часови отмествания.

## Пример за употреба

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Разчитане на 5-полево израз за работни дни (от понеделник до петък в 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (четвъртък).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Разчитане на 6-полево израз със секунди и стандартни макросиноними.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Планирано събитие на 29 февруари през високосна година: прескачане от 2024-02-29 на 4 години до 2028-02-29.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Невалидни изрази и часови отмествания извън допустимия диапазон връщат структурирани грешки.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Описание на интерфейса

- `CronExpr::parse`: разчитане на 5-полеви, 6-полеви или стандартни макросинонимни cron изрази.
- `CronExpr::next_fire_sec`: изчисляване на следващия времеви печат на задействане, строго по-голям от базовото време, въз основа на базов Unix времеви печат в секунди и часово отместване (`[-43200, 50400]` секунди).
- `Error` и `Result`: обхващат грешки за синтаксис на израза или излизане на полетата извън диапазона `InvalidExpr`, както и грешки за излизане на часовото отместване извън диапазона `InvalidTz`.

## Зависимости

- [thiserror](https://crates.io/crates/thiserror)
