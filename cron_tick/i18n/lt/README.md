# cron_tick

Visiškai Rust kalba įgyvendinta biblioteka, skirta 5 ir 6 laukų Grigaliaus kalendoriaus cron išraiškoms analizuoti ir kitam paleidimo momentui apskaičiuoti.

Pagrįsta tiksliomis Grigaliaus kalendoriaus aritmetikos operacijomis ir bitų kaukių paieška, nenaudoja išorinių laiko bibliotekų ar duomenų bazių komponentų. Palaiko standartinius 5 laukų (minutės, valandos, dienos, mėnesio, savaitės dienos) ir 6 laukų (sekundės, minutės, valandos, dienos, mėnesio, savaitės dienos) cron išraiškas, makroanalogus (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), sąrašus, intervalus, žingsnius bei teigiamus ir neigiamus laiko juostos poslinkius.

## Naudojimo pavyzdys

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Išanalizuota 5 laukų darbo dienų tvarkaraščio išraiška (nuo pirmadienio iki penktadienio 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (ketvirtadienis).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Išanalizuota 6 laukų išraiška su sekundžių lauku ir standartiniai makroanalogai.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Keliamųjų metų vasario 29 d. planas iš 2024-02-29 per 4 metus pereina į 2028-02-29.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Netinkamos išraiškos ir laiko juostos poslinkiai, viršijantys ribas, grąžina struktūruotą klaidą.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Sąsajos aprašymas

- `CronExpr::parse`: išanalizuoja 5 laukų, 6 laukų arba standartinio makroanalogo cron išraišką.
- `CronExpr::next_fire_sec`: remiantis baziniu Unix laiko žymeniu sekundėmis ir laiko juostos poslinkiu (`[-43200, 50400]` s) apskaičiuoja artimiausią paleidimo laiko ženklelį, esantį griežtai po bazinio laiko.
- `Error` ir `Result`: apima išraiškos sintaksės arba laukų ribų pažeidimo klaidą `InvalidExpr` bei laiko juostos poslinkio ribų pažeidimo klaidą `InvalidTz`.

## Priklausomybės

- [thiserror](https://crates.io/crates/thiserror)
