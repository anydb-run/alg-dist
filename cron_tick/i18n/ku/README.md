# cron_tick

Pirtûkxaneya şîrovekirina ekspresyonên cron ên takvîma Gregorî yên 5 qadan û 6 qadan û hesabkirina dema teqîna paşîn, ku bi Rusta saf hatiye pêkanîn.

Li ser hesabkirina takvîma Gregorî ya rast û lêgerîna bi maskên bitan hatiye pêkanîn; bi pirtûkxaneyên demê an pêkhateyên daneyan ên derveyî ve girêdayî nîne. Ekspresyonên standard ên 5 qadan (deqe, saet, roj, meh, hefte), 6 qadan (saniye, deqe, saet, roj, meh, hefte), navên alternatîf ên makroyan (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), lîste, navber, gav û dûrbûnên demjimêrê yên erênî û neyînî piştgirî dike.

## Mînakên bikaranînê

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Ekspresyona cron a 5 qadan ji bo rojên kar (Duşem heta În, 09:30) şîrove bikin.
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (Pêncşem).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Ekspresyona 6 qadan a bi qada saniyeyan û navên alternatîf ên standard ên makroyan şîrove bikin.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Di sala bi salvegera zêde de, roja 29ê Sibatê di plansaziyê de ji 2024-02-29 bi derbasbûna 4 salan derbasî 2028-02-29 dibe.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Ekspresyonên neqanûnî û dûrbûnên demjimêrê yên ji sînoran derketî xeletiyên avahîdar vedigerînin.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Danasîna navgînê

- `CronExpr::parse`: Ekspresyonên cron ên 5 qadan, 6 qadan an navên alternatîf ên standard ên makroyan şîrove dike.
- `CronExpr::next_fire_sec`: Li gorî demjimêra Unix a bingehîn a bi saniyeyan û dûrbûna demjimêrê (`[-43200, 50400]` saniye), demjimêra teqîna paşîn a ku bi tundî ji dema bingehîn mezintir e hesab dike.
- `Error` û `Result`: xeletiyên gramera ekspresyonê an derketina qadan ji sînoran `InvalidExpr` û xeletiyên derketina dûrbûna demjimêrê ji sînoran `InvalidTz` dihewînin.

## Girêdayîbûn

- [thiserror](https://crates.io/crates/thiserror)
