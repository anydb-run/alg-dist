# cron_tick

Biblioteca en Rust pur per analitzar expressions cron del calendari gregorià de 5 i 6 camps i calcular la propera hora de disparament.

Basada en aritmètica precisa del calendari gregorià i en la cerca per màscares de bits, no depèn de biblioteques externes de temps ni de components de base de dades. Admet els 5 camps estàndard (minut, hora, dia, mes i setmana), els 6 camps (segon, minut, hora, dia, mes i setmana), àlies macro (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), llistes, rangs, passos i desplaçaments horaris positius i negatius.

## Exemple d'ús

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Analitza una expressió cron de 5 camps per a dies laborables (de dilluns a divendres a les 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (dijous).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Analitza una expressió de 6 camps amb segons i àlies macro estàndard.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // El 29 de febrer d'un any de traspàs, la planificació salta 4 anys des de 2024-02-29 fins a 2028-02-29.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Les expressions invàlides i els desplaçaments horaris fora de límit retornen errors estructurats.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Descripció de la interfície

- `CronExpr::parse`: analitza expressions cron de 5 camps, de 6 camps o àlies macro estàndard.
- `CronExpr::next_fire_sec`: calcula, a partir d'una marca de temps Unix de referència en segons i d'un desplaçament horari (`[-43200, 50400]` segons), la marca de temps del pròxim disparament estrictament posterior a la referència.
- `Error` i `Result`: inclouen l'error de sintaxi o de límit de camp de l'expressió `InvalidExpr` i l'error de desplaçament horari fora de límit `InvalidTz`.

## Dependències

- [thiserror](https://crates.io/crates/thiserror)
