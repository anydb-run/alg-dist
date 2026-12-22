# cron_tick

Leabharlann iomlán Rust chun slonn cron Ghréagóraigh 5 réimse agus 6 réimse a pharsáil agus an chéad am spreagtha eile a ríomh.

Bunaithe ar chomhaireamh cruinn féilire Gréagóraigh agus ar fhiosrú masc bití, gan bheith ag brath ar leabharlanna ama seachtracha ná ar chomhpháirteanna stórais sonraí. Tacaíonn sí le 5 réimse caighdeánacha (mionaid, uair, lá, mí, seachtain), 6 réimse (soicind, mionaid, uair, lá, mí, seachtain), ainmneacha macracha (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), liostaí, raonta, céimeanna agus coigeartuithe deimhneacha agus diúltacha crios ama.

## Samplaí úsáide

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Parsáil slonn cron 5 réimse do laethanta oibre (9:30 ó Luan go hAoine).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (Déardaoin).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Parsáil slonn 6 réimse lena n-áirítear réimse na soicindí agus ainmneacha macracha caighdeánacha.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // I mbliain fhiadaí, pleanáilte an chéad shpreagadh eile ó 2024-02-29 a tharchur go 2028-02-29 (4 bhliain ar aghaidh).
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Filleann slonn neamhdhleathach nó coigeartú crios ama lasmuigh den raon earráid struchtúrtha.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Míniú ar an gcomhéadan

- `CronExpr::parse`: Parsálann slonn cron 5 réimse, 6 réimse nó ainm macracha caighdeánach.
- `CronExpr::next_fire_sec`: Ríomhann an chéad uainíocht spreagtha eile atá go docht níos mó ná an t-am bunaidh, bunaithe ar uainíocht Unix ar leibhéal na soicind agus ar choigeartú crios ama (`[-43200, 50400]` soicind).
- `Error` agus `Result`: Áirítear `InvalidExpr` le haghaidh earráidí sintaise slonn nó réimsí lasmuigh den raon, agus `InvalidTz` le haghaidh coigeartuithe crios ama lasmuigh den raon.

## Spleáchais

- [thiserror](https://crates.io/crates/thiserror)
