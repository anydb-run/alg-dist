# cron_tick

Бібліятэка, рэалізаваная на чыстым Rust, для разбору cron-выразаў з 5 і 6 палямі грыгарыянскага календара і вылічэння часу наступнага запуску.

Рэалізавана на дакладнай грыгарыянскай каляндарнай арыфметыцы і пошуку па бітавых масках, без залежнасці ад знешніх бібліятэк часу і кампанентаў баз даных. Падтрымлівае стандартныя 5 палёў (хвіліны, гадзіны, дзень, месяц, дзень тыдня), 6 палёў (секунды, хвіліны, гадзіны, дзень, месяц, дзень тыдня), макра-аліасы (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), спісы, дыяпазоны, крокі і дадатныя/адмоўныя зрухі часу паясоў.

## Прыклад выкарыстання

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Разбор 5-полевага cron-выразу для працоўных дзён (панядзелак–пятніца, 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (чацвер).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Разбор 6-полевага выразу з полем секунд і стандартных макра-аліасаў.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // План на 29 лютага ў высакосны год пераходзіць праз 4 гады з 2024-02-29 на 2028-02-29.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Няправільныя выразы і зрухі часу паясоў па-за межамі вяртаюць структураваныя памылкі.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Апісанне інтэрфейсу

- `CronExpr::parse`: разбірае cron-выраз з 5 палямі, 6 палямі або стандартны макра-аліас.
- `CronExpr::next_fire_sec`: на падставе базавага секундавага Unix-таймстампа і зруху часу паяса (`[-43200, 50400]` секунд) вылічвае таймстамп наступнага запуску, строга большы за базавы час.
- `Error` і `Result`: уключаюць памылку сінтаксісу выразу або выхаду поля за межы `InvalidExpr` і памылку выхаду зруху часу паяса за межы `InvalidTz`.

## Залежнасці

- [thiserror](https://crates.io/crates/thiserror)
