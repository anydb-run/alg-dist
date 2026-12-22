# cron_tick

Leabharlann ann an Rust glan airson abairtean cron 5-raon is 6-raon a rèir a' chalendair Ghrigoreach a mhìneachadh agus an ath àm brosnaidh obrachadh a-mach.

Stèidhichte air àireamhachadh calandair Grigoreach mionaideach agus lorg le masg-bhit, gun eisimeileachd air leabharlannan ùine no co-phàirtean stòr-dàta bhon taobh a-muigh. A' toirt taic do raointean àbhaisteach 5 (mionaid, uair, latha, mìos, seachdain), raointean 6 (diog, mionaid, uair, latha, mìos, seachdain), ainmean-altair macro (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), liostaichean, raointean, ceuman, agus oifseatan roinn-ùine dearbhach agus àicheil.

## Eisimpleir cleachdaidh

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Mìnichear abairt cron 5-raon airson làithean-obrach (Diluain gu Dihaoine aig 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (Diardaoin).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Mìnichear abairt 6-raon le raon diog agus ainmean-altair macro àbhaisteach.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Tha plana airson 29 Gearran ann am bliadhna-leum a' leum 4 bliadhna bho 2024-02-29 gu 2028-02-29.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Tha abairtean mì-laghail agus raoin-ùine taobh a-muigh nan crìochan a' tilleadh mhearachdan structaraichte.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Tuairisgeul nan eadar-aghaidhean

- `CronExpr::parse`: A' mìneachadh abairt cron 5-raon, 6-raon no ainm-altair macro àbhaisteach.
- `CronExpr::next_fire_sec`: A' obrachadh a-mach an ath thomhas-ama brosnaidh a tha gu teann nas motha na an t-àm bunaiteach, stèidhichte air tomhas-ama Unix bunaiteach ann an diogan agus oifset roinn-ùine (`[-43200, 50400]` diog).
- `Error` agus `Result`: A' còmhdach mhearachdan sintacs abairt no raon taobh a-muigh nan crìochan `InvalidExpr` agus mearachd oifset roinn-ùine taobh a-muigh nan crìochan `InvalidTz`.

## Eisimeileachdan

- [thiserror](https://crates.io/crates/thiserror)
