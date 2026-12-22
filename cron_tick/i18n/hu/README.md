# cron_tick

Tisztán Rust nyelven megvalósított könyvtár 5- és 6 mezős Gergely-naptár szerinti cron-kifejezések elemzésére és a következő futtatási idő kiszámítására.

A pontos Gergely-naptári naptári számításokon és bitmaszkos lekérdezéseken alapul, külső időkezelő könyvtárakra vagy adatbázis-összetevőkre nincs szüksége. Támogatja a szabványos 5 mezőt (perc, óra, nap, hónap, hétnap), a 6 mezőt (másodperc, perc, óra, nap, hónap, hétnap), a makró-aliasokat (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), valamint listákat, tartományokat, lépésközt és pozitív illetve negatív időeltolásokat.

## Használati példa

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // 5 mezős munkanapi időzítési kifejezés elemzése (hétfőtől péntekig 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (csütörtök).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Másodperceket tartalmazó 6 mezős kifejezés és szabványos makró-aliasok elemzése.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Szökőévben február 29-én ütemezett feladat: 2024-02-29-ről 4 év után 2028-02-29-re ugrik.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Érvénytelen kifejezések és a tartományon túli időeltolások strukturált hibát adnak.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Felületi ismertető

- `CronExpr::parse`: 5 mezős, 6 mezős vagy szabványos makró-alias cron-kifejezések elemzése.
- `CronExpr::next_fire_sec`: a megadott alapismeret Unix másodperces időbélyeg és időeltolás (`[-43200, 50400]` másodperc) alapján az alapismeretet szigorúan meghaladó következő futtatási időbélyeg kiszámítása.
- `Error` és `Result`: lefedi az érvénytelen kifejezés-szintaxist vagy mezőérték-tartományt jelző `InvalidExpr` hibát, valamint a tartományon túli időeltolást jelző `InvalidTz` hibát.

## Függőségek

- [thiserror](https://crates.io/crates/thiserror)
