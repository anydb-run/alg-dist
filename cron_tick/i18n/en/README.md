# cron_tick

A pure Rust library for parsing 5-field and 6-field Gregorian cron expressions and calculating next fire times.

Implemented using exact Gregorian calendar arithmetic and bitmask lookup, with no dependency on external time libraries or database components. Supports standard 5-field (minute, hour, day, month, weekday), 6-field (second, minute, hour, day, month, weekday), macro aliases (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), lists, ranges, steps, and positive/negative timezone offsets.

## Usage Examples

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Parse a 5-field weekday schedule expression (Monday to Friday 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (Thursday).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Parse a 6-field expression with a seconds field and standard macro aliases.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // The leap-year February 29 schedule jumps 4 years from 2024-02-29 to 2028-02-29.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Invalid expressions and out-of-range timezones return structured errors.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Interface Description

- `CronExpr::parse`: Parses 5-field, 6-field, or standard macro-alias cron expressions.
- `CronExpr::next_fire_sec`: Calculates the next fire timestamp strictly greater than the base time based on a base Unix timestamp in seconds and a timezone offset (`[-43200, 50400]` seconds).
- `Error` and `Result`: Cover expression syntax or field out-of-range error `InvalidExpr` and timezone offset out-of-range error `InvalidTz`.

## Dependencies

- [thiserror](https://crates.io/crates/thiserror)
