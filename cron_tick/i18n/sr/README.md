# cron_tick

Библиотека имплементирана искључиво у Rust-у за парсирање Грегоријанских cron израза са 5 и 6 поља и израчунавање следећег времена покретања.

Засинва се на прецизној аритметици Грегоријанског календара и претраживању помоћу битовских маски, без ослањања на спољне временске библиотеке или компоненте базе података. Подржава стандардна 5 поља (минут, сат, дан, месец, недеља), 6 поља (секунда, минут, сат, дан, месец, недеља), макро-алијасе (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), листе, опсеге, кораке, као и позитивне и негативне временске помераје.

## Пример употребе

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Парсира 5-пољни cron израз за радне дане (од понедељка до петка у 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (четвртак).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Парсира 6-пољни израз са пољем секунди и стандардне макро-алијасе.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // План за 29. фебруар у преступној години: прелазак са 2024-02-29 на 2028-02-29 са помаком од 4 године.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Неважећи изрази и временске зоне изван дозвољеног опсега враћају структуриране грешке.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Опис интерфејса

- `CronExpr::parse`: Парсира cron изразе са 5 поља, 6 поља или са стандардним макро-алијасима.
- `CronExpr::next_fire_sec`: На основу референтног Unix временског жига у секундама и временског помераја (`[-43200, 50400]` секунди) израчунава следећи временски жиг покретања који је строго већи од референтног времена.
- `Error` и `Result`: Обухватају грешку синтаксе израза или изласка поља изван дозвољеног опсега `InvalidExpr`, као и грешку временске зоне изван дозвољеног опсега `InvalidTz`.

## Зависности

- [thiserror](https://crates.io/crates/thiserror)
