# cron_tick

Bibliotekë e implementuar në Rust të pastër për analizimin e shprehjeve cron të kalendarit gregorian me 5 fusha dhe 6 fusha, si dhe për llogaritjen e kohës së aktivizimit të ardhshëm.

Bazohet në aritmetikë të saktë kalendarike gregoriane dhe kërkime me maska bitore, pa u mbështetur në biblioteka të jashtme kohore apo komponentë bazash të dhënash. Mbështet formatin standard me 5 fusha (minutë, orë, ditë, muaj, javë), formatin me 6 fusha (sekondë, minutë, orë, ditë, muaj, javë), pseudonimet makro (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), listat, intervalet, hapat si dhe zhvendosjet pozitive dhe negative të zonës kohore.

## Shembull përdorimi

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Analizon shprehjen cron me 5 fusha për ditët e punës (nga e hëna deri të premten në 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (e enjte).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Analizon shprehjen me 6 fusha që përfshin sekondat dhe pseudonimet standarde makro.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Për 29 shkurtin e vitit të rrumbullakët, planifikohet kalimi nga 2024-02-29 në 2028-02-29, duke kapërcyer 4 vjet.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Shprehjet e pavlefshme dhe zhvendosjet e zonës kohore jashtë intervalit kthejnë gabime të strukturuara.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Përshkrimi i ndërfaqes

- `CronExpr::parse`: Analizon shprehjet cron me 5 fusha, 6 fusha ose pseudonimet standarde makro.
- `CronExpr::next_fire_sec`: Llogarit vulën kohore të aktivizimit të ardhshëm, e cila është patjetër pas kohës bazë, duke u bazuar në vulën kohore bazë në sekonda Unix dhe zhvendosjen e zonës kohore (`[-43200, 50400]` sekonda).
- `Error` dhe `Result`: Përfshijnë gabimin `InvalidExpr` për sintaksën e shprehjes ose fushat jashtë intervalit, si dhe gabimin `InvalidTz` për zhvendosjen e zonës kohore jashtë intervalit.

## Varësi

- [thiserror](https://crates.io/crates/thiserror)
