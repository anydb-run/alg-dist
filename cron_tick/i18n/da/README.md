# cron_tick

Ren Rust-baseret bibliotek til tolkning af 5-felts- og 6-felts gregorianske cron-udtryk samt beregning af næste aktiveringstidspunkt.

Baseret på præcis gregoriansk kalendraritmetik og bitmaskebaseret søgning, uden afhængighed af eksterne tidbiblioteker eller databasemoduler. Understøtter standard 5-felt (minut, time, dag, måned, ugedag), 6-felt (sekund, minut, time, dag, måned, ugedag), makroaliaser (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), lister, intervaller, skridtstørrelser samt positive og negative tidszoneforskydninger.

## Brugseksempler

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Tolkning af 5-felts ugedagsudtryk (mandag–fredag 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (torsdag).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Tolkning af 6-feltsudtryk med sekundfelt samt standard makroaliaser.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Skudår: 29. februar planlægger et 4-årsspring fra 2024-02-29 til 2028-02-29.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Ugyldige udtryk og tidszoneforskydninger uden for grænserne returnerer strukturerede fejl.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Grænbesnit

- `CronExpr::parse`: Tolkning af 5-felts, 6-felts eller standard makroalias cron-udtryk.
- `CronExpr::next_fire_sec`: Beregner det næste aktiveringstidspunkt (strikt større end referencen) ud fra et basistidspunkt i Unix-sekunder og en tidszoneforskydning (`[-43200, 50400]` sekunder).
- `Error` og `Result`: Dækker udtrykssyntaks- eller feltovergrænsningsfejl `InvalidExpr` samt tidszoneforskydningsovergrænsningsfejl `InvalidTz`.

## Afhængigheder

- [thiserror](https://crates.io/crates/thiserror)
