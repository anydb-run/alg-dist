# cron_tick

Библиотека имплементирана во чист Rust за парсирање на 5-полеви и 6-полеви cron изрази според грегоријанскиот календар и пресметување на следното време на активирање.

Имплементирана врз основа на прецизна грегоријанска календарска аритметика и пребарување со битови маски, без зависност од надворешни временски библиотеки и компоненти за бази на податоци. Поддржува стандардни 5 полиња (минута, час, ден, месец, ден од неделата), 6 полиња (секунда, минута, час, ден, месец, ден од неделата), макро-алијаси (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), списоци, опсези, чекори и позитивни и негативни временски отстапувања.

## Пример за употреба

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Парсирање на 5-полеви израз за работни денови (од понеделник до петок во 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (четврток).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Парсирање на 6-полеви израз со секунди и стандардни макро-алијаси.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Планот за 29 февруари во престапна година преминува од 2024-02-29, прескокнувајќи 4 години, до 2028-02-29.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Невалидните изрази и временските отстапувања надвор од опсегот враќаат структурирана грешка.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Опис на интерфејсот

- `CronExpr::parse`: Парсира 5-полеви, 6-полеви или стандарден макро-алијас cron израз.
- `CronExpr::next_fire_sec`: Врз основа на референтна Unix временска ознака во секунди и временско отстапување (`[-43200, 50400]` секунди), ја пресметува временската ознака на следното активирање строго поголема од референтното време.
- `Error` и `Result`: Ги опфаќаат грешките од синтакса на изразот или полиња надвор од опсегот `InvalidExpr` и грешките од временско отстапување надвор од опсегот `InvalidTz`.

## Зависности

- [thiserror](https://crates.io/crates/thiserror)
