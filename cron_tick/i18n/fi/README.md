# cron_tick

Täysin Rustilla toteutettu Gregoriaanisen kalenterin 5- ja 6-kenttäisten cron-ilmausten analysointiin ja seuraavan ajoitusaian laskemiseen tarkoitettu kirjasto.

Toteutettu tarkan Gregoriaanisen kalenterin laskennan ja bittimaskien hakuun perustuen, ei ole riippuvainen ulkoisista aikakirjastoista tai tietokantakomponenteista. Tukee tavanomaista 5-kenttäistä muotoa (minuutti, tunti, päivä, kuukausi, viikkopäivä), 6-kenttäistä muotoa (sekunti, minuutti, tunti, päivä, kuukausi, viikkopäivä), makronimikkeitä (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), luetteloita, alueita, askelia sekä positiivisia ja negatiivisia aikavyöhykepoikkeamia.

## Käyttöesimerkki

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Analysoi 5-kenttäinen arkipäivien ajoitusilmaus (ma–pe klo 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (torstai).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Analysoi sekuntikentällinen 6-kenttäinen ilmaus sekä tavanomaiset makronimikkeet.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Karkausvuoden 29. helmikuuta koskeva ajoitus siirtyy vuodesta 2024-02-29 neljän vuoden välein vuoteen 2028-02-29.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Epäkelvolliset ilmaukset ja aikavyöhykkeiden rajojen ylitykset palauttavat strukturoidun virheen.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Rajapintaseloste

- `CronExpr::parse`: analysoi 5- tai 6-kenttäisen cron-ilmauksen tai tavanomaisen makronimikkeen.
- `CronExpr::next_fire_sec`: laskee perusajan Unix-ajan sekuntileiman ja aikavyöhykepoikkeaman (`[-43200, 50400]` sekuntia) perusteella seuraavan, perusajaa tiukasti myöhemmän ajoituksen sekuntileiman.
- `Error` ja `Result`: kattavat ilmauksen syntaksivirheet tai kenttärajauksia ylittävät virheet `InvalidExpr` sekä aikavyöhykepoikkeaman rajoja ylittävät virheet `InvalidTz`.

## Riippuvuudet

- [thiserror](https://crates.io/crates/thiserror)
