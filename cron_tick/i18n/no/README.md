# cron_tick

Bibliotek i ren Rust for parsing og beregning av neste utløsningstidspunkt for gregorianske cron-uttrykk med 5 felt og 6 felt.

Basert på nøyaktig gregoriansk kalenderaritmetikk og bitmaske-oppslag, uten avhengighet av eksterne tidbibliotek eller databasakomponenter. Understøtter standard 5-felts (minutt, time, dag, måned, ukedag), 6-felts (sekund, minutt, time, dag, måned, ukedag), makroaliaser (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), lister, intervaller, steg og positive/negative tidsforskyvninger.

## Eksempel på bruk

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Parserer 5-felts ukedagsuttrykk for arbeidsdager (mandag–fredag kl. 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (torsdag).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Parserer 6-feltsuttrykk med sekundfelt og standard makroaliaser.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // 29. februar i skårår: planlegging fra 2024-02-29 spretter over 4 år til 2028-02-29.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Ugyldige uttrykk og tidsforskyvninger utenfor tillatt intervall gir strukturerte feil.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## API-beskrivelse

- `CronExpr::parse`: Parserer 5-felts-, 6-felts- eller standard makroalias cron-uttrykk.
- `CronExpr::next_fire_sec`: Beregner neste utløsningstidspunkt strikt større enn referansetidspunktet, gitt et referanse Unix-tidstempel i sekunder og en tidsforskyvning (`[-43200, 50400]` sekunder).
- `Error` og `Result`: Dekkker syntaksfeil i uttrykk eller felt utenfor tillatt område (`InvalidExpr`) og tidsforskyvning utenfor tillatt område (`InvalidTz`).

## Avhengigheter

- [thiserror](https://crates.io/crates/thiserror)
