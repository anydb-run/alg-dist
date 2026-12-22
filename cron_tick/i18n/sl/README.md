# cron_tick

Knjižnica v čistem Rustu za razčlenjevanje gregorijanskih cron izrazov s 5 in 6 polji ter izračunavanje časa naslednjega sproženja.

Temelji na natančni gregorijanski aritmetiki in iskanju z bitnimi maskami, ne uporablja pa zunanjih knjižnic za delo s časom ali podatkovnih baz. Podpira standardne izraze s 5 polji (minute, ure, dnevi, meseci, tedni), izraze s 6 polji (sekunde, minute, ure, dnevi, meseci, tedni), makro-psevdonime (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), sezname, razpone, korake ter pozitivne in negativne časovne premike.

## Primer uporabe

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Razčleni 5-poljni izraz za delovnike (od ponedeljka do petka ob 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (četrtek).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Razčleni 6-poljni izraz s sekundami in standardne makro-psevdonime.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Na prestopno leto 29. februarja načrtuje preskok iz 2024-02-29 za 4 leta naprej na 2028-02-29.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Neveljavni izrazi in časovni premiki zunaj dovoljenega območja vrnejo strukturirane napake.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Opis vmesnika

- `CronExpr::parse`: razčleni 5-poljne, 6-poljne ali standardne makro-psevdonimne cron izraze.
- `CronExpr::next_fire_sec`: na podlagi referenčnega Unix-časa v sekundah in časovnega premika (v območju `[-43200, 50400]` sekund) izračuna časovni žig naslednjega sproženja, ki je strogo večji od referenčnega časa.
- `Error` in `Result`: zajamata napake zaradi sintakse izraza ali polj zunaj dovoljenega območja `InvalidExpr` ter napake zaradi časovnega premika zunaj dovoljenega območja `InvalidTz`.

## Odvisnosti

- [thiserror](https://crates.io/crates/thiserror)
