# cron_tick

'n Biblioteek wat volledig in Rust geïmplementeer is vir die ontleding van Gregoriaanse cron-uitdrukkings met 5 en 6 velde en die berekening van die volgende afvuurtyd.

Gebaseer op akkurate Gregoriaanse kalenderberekeninge en bitmasker-soektogte, sonder afhanklikheid van eksterne tydbiblioteke of databasis-komponente. Ondersteun standaard 5 velde (minuut, uur, dag, maand, week), 6 velde (sekonde, minuut, uur, dag, maand, week), makro-aliases (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), lyste, reekse, stapgroottes en positiewe en negatiewe tydsoneverskuiwings.

## Gebruiksvoorbeeld

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Ontleed 'n 5-veld cron-uitdrukking vir werksdae (Maandag tot Vrydag 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (Donderdag).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Ontleed 'n 6-veld-uitdrukking met sekondes en standaardmakro-aliases.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Die 29 Februarie-skema in 'n skrikkeljaar spring van 2024-02-29 oor 4 jaar na 2028-02-29.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Ongeldige uitdrukkings en tydsones buite die toegelate reikwydte gee gestruktureerde foute terug.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Koppelvlakbeskrywing

- `CronExpr::parse`: Ontleed 'n cron-uitdrukking met 5 velde, 6 velde of 'n standaardmakro-alias.
- `CronExpr::next_fire_sec`: Bereken die volgende afvuurtydstempel wat streng groter as die verwysingstyd is, op grond van 'n verwysings-Unix-tydstempel in sekondes en 'n tydsoneverskuiwing (`[-43200, 50400]` sekondes).
- `Error` en `Result`: Dek foute weens uitdrukkingsintaksis of velde wat buite perke is (`InvalidExpr`), en foute weens 'n tydsoneverskuiwing wat buite perke is (`InvalidTz`).

## Afhanklikhede

- [thiserror](https://crates.io/crates/thiserror)
