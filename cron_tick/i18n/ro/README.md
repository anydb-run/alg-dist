# cron_tick

Bibliotecă implementată pur în Rust pentru parsarea expresiilor cron Gregoriene cu 5 și 6 câmpuri și calcularea următoarei ore de declanșare.

Implementată pe baza unor calcule calendaristice Gregoriene precise și a interogărilor prin măști de biți, fără a depinde de biblioteci externe de timp sau de componente de bază de date. Suportă formatul standard cu 5 câmpuri (minut, oră, zi, lună, săptămână), formatul cu 6 câmpuri (secundă, minut, oră, zi, lună, săptămână), aliasuri macro (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), liste, intervale, pași, precum și deplasări pozitive și negative ale fusului orar.

## Exemplu de utilizare

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Parsează o expresie cron cu 5 câmpuri pentru zilele lucrătoare (luni până vineri, la 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (joi).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Parsează o expresie cu 6 câmpuri care include secunde și aliasuri macro standard.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Într-un an bisect, o sarcină programată pe 29 februarie 2024 trebuie să sară peste 4 ani, până la 2028-02-29.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Expresiile invalide și deplasările de fus orar în afara intervalului returnează erori structurate.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Descrierea interfeței

- `CronExpr::parse`: Parsează expresii cron cu 5 sau 6 câmpuri, precum și aliasuri macro standard.
- `CronExpr::next_fire_sec`: Calculează următorul timestamp de declanșare strict ulterior timpului de referință, pe baza unui timestamp Unix în secunde și a unei deplasări a fusului orar (între `-43200` și `50400` secunde).
- `Error` și `Result`: Acoperă erorile de sintaxă a expresiei sau de depășire a intervalului câmpurilor (`InvalidExpr`), precum și erorile de depășire a intervalului de deplasare a fusului orar (`InvalidTz`).

## Dependențe

- [thiserror](https://crates.io/crates/thiserror)
