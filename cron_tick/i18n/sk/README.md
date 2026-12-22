# cron_tick

Knihovna na analyzovanie 5-políkových aj 6-políkových gregoriánskych cron výrazov a výpočet ďalšieho časova spustenia, implementovaná v čistom Raste.

Implementácia založená na presnej gregoriánskej kalendárnej aritmetike a vyhľadávaní pomocou bitových masiek, bez závislosti od externých časových knižníc ani databázových komponentov. Podporuje štandardné 5-políkové (minúty, hodiny, deň, mesiac, deň v týždni) a 6-políkové (sekundy, minúty, hodiny, deň, mesiac, deň v týždni) form

## Príklad použitia

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Analýza 5-poľového výrazu pre pracovné dni (po–pi o 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (štvrtok).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Analýza 6-poľového výrazu so sekundovým polom a štandardných makroaliasov.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Pri priestupnom roku je plánovaný skok o 4 rokov zo 29. 2. 2024 na 29. 2. 2028.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Neplatný výraz a posun časového pásma mimo rozsahu vrátia štruktúrovanú chybu.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Popis rozhrania

- `CronExpr::parse`: Analyzuje 5-poľový, 6-poľový alebo štandardný makroalias cronového výrazu.
- `CronExpr::next_fire_sec`: Na základe referenčnej Unix časovej pečiatky v sekundách a posunu časového pásma (`[-43200, 50400]` s) vypočíta časovú pečiatku najbližšieho spustenia prísne väčšiu ako referenčný čas.
- `Error` a `Result`: Zahŕňajú chybu `InvalidExpr` (nesprávna syntaxe výrazu alebo pol mimo rozsahu) a chybu `InvalidTz` (posun časového pásma mimo rozsahu).

## Závislosti

- [thiserror](https://crates.io/crates/thiserror)
