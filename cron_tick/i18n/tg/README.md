# cron_tick

Китобхонаи таҳлили ифодаҳои cron-и тақвими Григорианӣ бо 5 ва 6 майдон ва ҳисобкунии вақти навбатии фаъолшавӣ, ки комилан бо Rust амалӣ шудааст.

Бар асоси ҳисобҳои дақиқи тақвими Григорианӣ ва ҷустуҷӯ бо ниқобҳои биттӣ амалӣ шуда, ба китобхонаҳои берунии вақт ё ҷузъҳои пойгоҳи додаҳо такя намекунад. Ифодаҳои стандартии 5-майдона (дақиқа, соат, рӯз, моҳ, ҳафта), 6-майдона (сония, дақиқа, соат, рӯз, моҳ, ҳафта), номҳои макроӣ (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), рӯйхатҳо, диапазонҳо, қадамҳо ва ҷойивазкуниҳои мусбат ва манфии минтақаи вақтро дастгирӣ мекунад.

## Мисоли истифода

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Таҳлили ифодаи вақти 5-майдона барои рӯзҳои корӣ (душанбе то ҷумъа, 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (панҷшанбе).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Таҳлили ифодаи 6-майдона бо майдони сония ва номҳои макрои стандартӣ.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Нақшаи 29-уми феврали соли кабиса аз 2024-02-29 баъди 4 сол ба 2028-02-29 мегузарад.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Ифодаҳои ғайриқонунӣ ва минтақаҳои вақти берун аз ҳудуд хатоҳои сохторёфта бармегардонанд.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Шарҳи интерфейс

- `CronExpr::parse`: ифодаи cron-и 5-майдона, 6-майдона ё номи макрои стандартиро таҳлил мекунад.
- `CronExpr::next_fire_sec`: дар асоси тамғаи вақти Unix то сония ва ҷойивазкунии минтақаи вақт (аз `-43200` то `50400` сония) тамғаи вақти навбатии фаъолшавиро ҳисоб мекунад, ки қатъан аз вақти асосӣ дертар аст.
- `Error` ва `Result`: хатоҳои синтаксиси ифода ё берун аз ҳудуд будани майдонҳо (`InvalidExpr`) ва хатоҳои берун аз ҳудуд будани ҷойивазкунии минтақаи вақт (`InvalidTz`) фаро мегиранд.

## Вобастагиҳо

- [thiserror](https://crates.io/crates/thiserror)
