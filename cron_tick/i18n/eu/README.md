# cron_tick

Rust garbiko liburutegia gregorianoko kalendarioaren 5 eta 6 eremeko cron-azalerak analizatzeko eta hurrengo aktibazio-ordua kalkulatzeko.

Gregorianoko kalendarioaren zehaz-mezko aritmetikan eta bit-maskeen bilketan oinarritutako inplementazioa, denbora-liburutegi kanpokoetarik ez databasetako osagaietarik menpe gabe. 5 eremoko estandarra (minutura, ordua, eguna, hilabetea, astea), 6 eremokoa (segundua, minutura, ordua, eguna, hilabetea, astea), makro-aliasak (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), zerrendak, tartek, urratsak eta tso-desplazamendu positibo eta negatiboak onartzen ditu.

## Erabilera-adibidea

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // 5 eremeko lanegunetako cron-azalera analizatu (astelehentik ostiralera 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (osteguna).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Segundu-eremua duen 6 eremeko azalera eta makro-alias estandarrak analizatu.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Bihurki-urtean otsailaren 29a: 2024-02-29tik 4 urteko salto batez 2028-02-29ra.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Azalera baliogabeek eta mugak gainditutako tsoek akats estrukturatuak itzultzen dituzte.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Interfazearen azalpena

- `CronExpr::parse`: 5 eremeko, 6 eremeko edo makro-alias estandarrak diren cron-azalerak analizatzen ditu.
- `CronExpr::next_fire_sec`: oinarri Unix segundu-ordu-markaren eta tso-desplazamenduari (`[-43200, 50400]` segundo) oinarrituta, oinarri-denboraren gainetik zeharo handiagoa den hurrengo aktibazio-ordu-marka kalkulatzen du.
- `Error` eta `Result`: azalera sintaksikoak edo eremuen mugak gainditzeko akatsak (`InvalidExpr`) eta tso-desplazamenduen mugak gainditzeko akatsak (`InvalidTz`) barne hartzen ditu.

## Menpekotasunak

- [thiserror](https://crates.io/crates/thiserror)
