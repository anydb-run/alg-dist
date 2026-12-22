# cron_tick

Ett bibliotek i ren Rust för parsning av 5- och 6-fältiga gregorianska cron-uttryck och beräkning av nästa aktiveringstid.

Baserat på exakt gregoriansk kalenderaritmetik och bitmaskbaserad uppslagning, utan beroenden på externa tidsbibliotek eller databaskomponenter. Stöder standardmässiga 5-fältiga (minut, timme, dag, månad, veckodag), 6-fältiga (sekund, minut, timme, dag, månad, veckodag), makroalias (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), listor, intervall, steg samt positiva och negativa tidszonsförskjutningar.

## Användningsexempel

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Tolkar ett 5-fältigt schemalagt uttryck för vardagar (måndag–fredag 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (torsdag).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Tolkar ett 6-fältigt uttryck med sekundfält och standardmakroalias.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Schemat för den 29 februari under skottår hoppar 4 år från 2024-02-29 till 2028-02-29.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Ogiltiga uttryck och tidszoner utanför tillåtet intervall returnerar strukturerade fel.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Gränssnittsbeskrivning

- `CronExpr::parse`: tolkar cron-uttryck med 5 fält, 6 fält eller standardmakroalias.
- `CronExpr::next_fire_sec`: beräknar, utifrån en Unix-tidsstämpel i sekunder som referens och en tidszonsförskjutning (`[-43200, 50400]` sekunder), tidsstämpeln för nästa triggning som är strikt större än referenstiden.
- `Error` och `Result`: omfattar felet `InvalidExpr` för uttryckssyntax eller fält utanför tillåtet intervall, samt felet `InvalidTz` för tidszonsförskjutning utanför tillåtet intervall.

## Beroenden

- [thiserror](https://crates.io/crates/thiserror)
