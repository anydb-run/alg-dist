# cron_tick

Isang purong Rust na library para sa pag-parse ng 5-field at 6-field na Gregorian calendar cron expression at pagkalkula ng susunod na oras ng pag-trigger。

Ipinapatupad batay sa tumpak na aritmetika ng Gregorian calendar at bitmask lookup, nang hindi umaasa sa mga external na time library at database component. Sinusuportahan ang standard na 5-field（minuto, oras, araw, buwan, linggo）, 6-field（segundo, minuto, oras, araw, buwan, linggo）, macro aliases（`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`）, listahan, saklaw, increment, at positive/negative timezone offset。

## Halimbawa ng paggamit

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // I-parse ang 5-field na weekday schedule expression（Lunes hanggang Biyernes 09:30）。
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC（Huwebes）。
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // I-parse ang 6-field na expression na may segundo field at ang mga standard na macro alias。
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Ang leap year na planong Pebrero 29 ay lumaktaw ng 4 na taon mula 2024-02-29 patungong 2028-02-29。
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Ang mga di-wastong expression at timezone na lampas sa saklaw ay nagbabalik ng structured na error。
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Paglalarawan ng interface

- `CronExpr::parse`：Nagpa-parse ng 5-field, 6-field, o standard macro alias na cron expression。
- `CronExpr::next_fire_sec`：Kinakalkula ang susunod na trigger timestamp na mahigpit na mas malaki kaysa sa base time, batay sa base Unix second-level timestamp at timezone offset（`[-43200, 50400]` segundo）。
- `Error` at `Result`：Sakop nito ang mga error sa expression syntax o field na lampas sa saklaw na `InvalidExpr` at error sa timezone offset na lampas sa saklaw na `InvalidTz`。

## Mga dependency

- [thiserror](https://crates.io/crates/thiserror)
