# cron_tick

Llyfrgell wedi'i gweithredu yn Rust pur ar gyfer dosrannu ymadroddion cron 5 maes a 6 maes y calendr Gregoraidd a chyfrifo'r amser tanio nesaf.

Wedi'i weithredu ar sail rhifyddeg calendr Gregoraidd fanwl a chwiliad mwgwd didau, heb ddibynnu ar lyfrgell amser na chydrannau cronfa ddata allanol. Yn cefnogi 5 maes safonol (munud, awr, diwrnod, mis, wythnos), 6 maes (eiliad, munud, awr, diwrnod, mis, wythnos), macro-aliasau (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), rhestrau, ystodau, camau, a gwrthbwyso parth amser positif a negyddol.

## Enghraifft o ddefnydd

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Dosrannu ymadrodd amseru 5 maes ar gyfer diwrnod gwaith (Llun i Wener 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (dydd Iau).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Dosrannu ymadrodd 6 maes gyda maes eiliad a macro-aliasau safonol.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Mae trefniant 29 Chwefror blwyddyn naid yn neidio 4 blynedd o 2024-02-29 i 2028-02-29.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Mae ymadrodd annilys a pharth amser y tu allan i'r terfynau yn dychwelyd gwall strwythuredig.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Nodiadau ar y rhyngwyneb

- `CronExpr::parse`: dosrannu ymadrodd cron 5 maes, 6 maes, neu macro-alias safonol.
- `CronExpr::next_fire_sec`: cyfrifo'r stamp amser tanio nesaf sy'n hollol fwy na'r amser sylfaen, yn seiliedig ar stamp amser lefel eiliadau Unix sylfaenol a gwrthbwyso parth amser (`[-43200, 50400]` eiliad).
- `Error` a `Result`: yn cynnwys gwall cystrawen ymadrodd neu faes y tu allan i'r terfynau `InvalidExpr` a gwall gwrthbwyso parth amser y tu allan i'r terfynau `InvalidTz`.

## Dibyniaethau

- [thiserror](https://crates.io/crates/thiserror)
