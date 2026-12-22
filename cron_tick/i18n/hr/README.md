# cron_tick

Knjižnica u čistom Rustu za parsiranje cron izraza u Gregorijanskom kalendaru s 5 i 6 polja te izračunavanje sljedećeg trenutka pokretanja.

Temelji se na preciznoj aritmetici Gregorijanskog kalendara i pretraživanju pomoću bitovnih maski, bez ovisnosti o vanjskim vremenskim knjižnicama ili komponentama baze podataka. Podržava standardne 5-poljne (minute, sati, dan, mjesec, tjedan) i 6-poljne (sekunde, minute, sati, dan, mjesec, tjedan) izraze, makro-aliase (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), liste, raspone, korake te pozitivne i negativne pomake vremenskih zona.

## Primjeri uporabe

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Parsiranje 5-poljnog cron izraza za radne dane (ponedjeljak–petak, 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (četvrtak).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Parsiranje 6-poljnog izraza s poljem za sekunde te standardnih makro-aliasa.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Plan za 29. veljaču u prijestupnoj godini prelazi iz 2024-02-29 na 2028-02-29, preskačući 4 godine.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Nevaljani izrazi i vremenske zone izvan dopuštenog raspona vraćaju strukturirane pogreške.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Opis sučelja

- `CronExpr::parse`: parsira 5-poljne, 6-poljne ili standardne makro-alias cron izraze.
- `CronExpr::next_fire_sec`: na temelju referentnog Unix vremenskog potpisa u sekundama i pomaka vremenske zone (`[-43200, 50400]` s) izračunava vremenski potpis sljedećeg trenutka pokretanja koji je strogo veći od referentnog vremena.
- `Error` i `Result`: obuhvaćaju pogreške sintakse izraza ili polja izvan dopuštenog raspona (`InvalidExpr`) te pogreške pomaka vremenske zone izvan dopuštenog raspona (`InvalidTz`).

## Ovisnosti

- [thiserror](https://crates.io/crates/thiserror)
