# cron_tick

Rust телендә генә гамәлгә ашырылган, 5 һәм 6 кырлы Григориан календаре cron-экспрессияләрен анализлау һәм киләсе эшләү вакытын исәпләү китапханәсе.

Григориан календаре арифметикасының төгәллегенә һәм битле маска буенча эзләүгә нигезләнгән, тышкы вакыт китапханәләреннән һәм мәгълүмат базасы компонентларыннан бәйле түгел. Стандарт 5 кырны (минут, сәгать, көн, ай, атна), 6 кырны (секунд, минут, сәгать, көн, ай, атна), макронимнарны (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), исемлекләрне, диапазоннарны, адымнарны һәм уңай/тискәре вакыт зонасы тайпылышларын тәэмин итә.

## Куллану мисалы

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // 5 кырлы, эш көннәрендә эшләүче вакыт экспрессиясен анализлау (дүшәмбедән җомгага кадәр 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (пәнҗешәмбе).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Секунд кыры булган 6 кырлы экспрессияне һәм стандарт макронимнарны анализлау.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Кәбисә елның 29 февраленә билгеләнгән план 2024-02-29 дан 4 ел сикереп 2028-02-29 га күчә.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Яраксыз экспрессияләр һәм чиктән тыш вакыт зоналары структуралаштырылган хата кайтара.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Интерфейс тасвирламасы

- `CronExpr::parse`: 5 кырлы, 6 кырлы яки стандарт макронимлы cron-экспрессияне анализлый.
- `CronExpr::next_fire_sec`: башлангыч Unix секунд вакыт тамгасына һәм вакыт зонасы тайпылышына (`[-43200, 50400]` секунд) таянып, башлангыч вакыттан катгый зуррак булган киләсе эшләү вакыты тамгасын исәпли.
- `Error` һәм `Result`: экспрессия синтаксисы яки кырларның чиктән тыш булуы өчен `InvalidExpr` хатасын, вакыт зонасы тайпылышының чиктән тыш булуы өчен `InvalidTz` хатасын үз эченә ала.

## Бәйлелекләр

- [thiserror](https://crates.io/crates/thiserror)
