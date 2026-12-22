# cron_tick

Tīrā Rust valodā realizēta bibliotēka 5 un 6 lauku Gregora kalendāra cron izteiksmju parsēšanai un nākamās aktivizēšanas laika aprēķināšanai.

Balstīta uz precīzu Gregora kalendāra aritmētiku un bitu masku meklēšanu, neizmantojot ārējas laika bibliotēkas vai datubāzu komponentus. Atbalsta standarta 5 laukus (minūtes, stundas, dienu, mēnesi un nedēļu), 6 laukus (sekundes, minūtes, stundas, dienu, mēnesi un nedēļu), makro aliasus (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), sarakstus, diapazonus, soļus, kā arī pozitīvus un negatīvus laika zonas novirzes.

## Lietošanas piemērs

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Parsē 5 lauku darbdienas cron izteiksmi (no pirmdienas līdz piektdienai plkst. 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (ceturtdiena).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Parsē 6 lauku izteiksmi ar sekundēm un standarta makro aliasus.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Pienākamā gada 29. februāra plāns pāriet no 2024-02-29 4 gadu solī uz 2028-02-29.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Nederīgas izteiksmes un laika zonas novirzes ārpus robežām atgriež strukturētu kļūdu.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Saskarnes apraksts

- `CronExpr::parse`: parsē 5 lauku, 6 lauku vai standarta makro aliasu cron izteiksmes.
- `CronExpr::next_fire_sec`: pamatojoties uz bāzes laika zīmogu sekundēs un laika zonas novirzi (`[-43200, 50400]` sekundes), aprēķina nākamo aktivizēšanas laika zīmogu, kas ir stingri lielāks par bāzes laiku.
- `Error` un `Result`: ietver izteiksmes sintakses vai lauku robežu pārkāpuma kļūdas `InvalidExpr`, kā arī laika zonas novirzes robežu pārkāpuma kļūdas `InvalidTz`.

## Atkarības

- [thiserror](https://crates.io/crates/thiserror)
