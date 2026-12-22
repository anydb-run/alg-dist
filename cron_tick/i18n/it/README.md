# cron_tick

Libreria in Rust puro per l'analisi di espressioni cron del calendario gregoriano a 5 e 6 campi e per il calcolo della prossima attivazione.

Implementata con aritmetica calendariale gregoriana precisa e ricerca tramite maschere di bit, senza dipendenza da librerie temporali esterne né da componenti di database. Supporta i 5 campi standard (minuti, ore, giorno, mese, settimana), i 6 campi (secondi, minuti, ore, giorno, mese, settimana), alias macro (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), liste, intervalli, passi e scostamenti orari positivi e negativi.

## Esempio di utilizzo

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Analizza un'espressione cron a 5 campi per un orario feriale (lunedì-venerdì alle 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (giovedì).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Analizza un'espressione a 6 campi con secondi e alias macro standard.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Per il 29 febbraio di un anno bisestile, pianifica un salto da 2024-02-29 a 2028-02-29, saltando 4 anni.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Le espressioni non valide e gli scostamenti orari fuori limite restituiscono errori strutturati.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Descrizione delle interfacce

- `CronExpr::parse`: analizza espressioni cron a 5 o 6 campi, oppure alias macro standard.
- `CronExpr::next_fire_sec`: calcola il timestamp della prossima attivazione, strettamente successivo al tempo di riferimento, in base a un timestamp Unix a secondi e a uno scostamento orario compreso nell'intervallo `[-43200, 50400]` secondi.
- `Error` e `Result`: includono l'errore `InvalidExpr` per sintassi dell'espressione o campi fuori limite e l'errore `InvalidTz` per scostamenti orari fuori limite.

## Dipendenze

- [thiserror](https://crates.io/crates/thiserror)
