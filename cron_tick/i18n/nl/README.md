# cron_tick

Een bibliotheek, volledig in Rust geschreven, voor het parsen van Gregoriaanse cron-expressies met 5 en 6 velden en het berekenen van de volgende activeringstijd.

Gebaseerd op exacte Gregoriaanse kalenderrekeningen en zoeken via bitmasks, zonder afhankelijkheid van externe tijdbibliotheken of databasecomponenten. Ondersteunt standaard 5-veldnotatie (minuut, uur, dag, maand, week), 6-veldnotatie (seconde, minuut, uur, dag, maand, week), macro-aliassen (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), lijsten, bereiken, stappen en positieve of negatieve tijdzoneverschuivingen.

## Gebruiksvoorbeeld

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Parse een 5-veld cron-expressie voor werkdagen (maandag t/m vrijdag om 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (donderdag).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Parse een 6-veld expressie met een secondenveld en standaard macro-aliassen.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Een geplande taak op 29 februari in een schrikkeljaar springt van 2024-02-29 over 4 jaar naar 2028-02-29.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Ongeldige expressies en tijdzoneverschuivingen buiten het toegestane bereik retourneren een gestructureerde fout.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Interfacebeschrijving

- `CronExpr::parse`: parseert cron-expressies met 5 of 6 velden, of standaard macro-aliassen.
- `CronExpr::next_fire_sec`: berekent, op basis van een referentie-timestamp in Unix-seconden en een tijdzoneverschuiving (binnen `[-43200, 50400]` seconden), de volgende activeringstimestamp die strikt na de referentietijd valt.
- `Error` en `Result`: omvatten fouten voor expressies met onjuiste syntaxis of velden buiten het bereik (`InvalidExpr`) en fouten voor tijdzoneverschuivingen buiten het bereik (`InvalidTz`).

## Afhankelijkheden

- [thiserror](https://crates.io/crates/thiserror)
