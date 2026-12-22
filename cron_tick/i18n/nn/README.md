# cron_tick

Eit bibliotek rein implementert i Rust for å analysere cron-uttrykk med 5 og 6 felt i den gregorianske kalenderen og rekne ut tidspunktet for neste utløysing.

Implementert med presis kalenderrekning i den gregorianske kalenderen og søk med bitmasker, utan avhengnad av eksterne tidsbibliotek eller databasekomponentar. Støttar standard 5 felt (minutt, time, dag, månad, veke), 6 felt (sekund, minutt, time, dag, månad, veke), makroalias (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), lister, intervall, steg og positive og negative tidsoneavvik.

## Brukardøme

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Analyser eit 5-felts cron-uttrykk for arbeidsdagar (09:30 frå måndag til fredag).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (torsdag).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Analyser eit 6-felts uttrykk med sekundfelt og standard makroalias.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Ein plan for 29. februar i eit skotår skal hoppe frå 2024-02-29 fire år fram til 2028-02-29.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Ugyldige uttrykk og tidsoneavvik utanfor området gjev strukturerte feil.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Grensesnittskildring

- `CronExpr::parse`: Analyserer cron-uttrykk med 5 eller 6 felt, eller standard makroalias.
- `CronExpr::next_fire_sec`: Reknar ut tidspunktet for neste utløysing som er strengt etter eit gjeve Unix-tidsstempel i sekund og eit tidsoneavvik (`[-43200, 50400]` sekund).
- `Error` og `Result`: Dekkar feil i uttrykksyntaksen eller felt utanfor området, `InvalidExpr`, og feil når tidsoneavviket er utanfor området, `InvalidTz`.

## Avhengnader

- [thiserror](https://crates.io/crates/thiserror)
