# cron_tick

Biblioteka w czystym Rust do parsowania 5- i 6-polowych wyrażeń cron kalendarza gregoriańskiego oraz obliczania czasu następnego uruchomienia.

Zrealizowana w oparciu o precyzyjną arytmetykę kalendarza gregoriańskiego i wyszukiwanie z wykorzystaniem masek bitowych, bez zależności od zewnętrznych bibliotek czasu czy komponentów bazodanowych. Obsługuje standardowe 5 pól (minuta, godzina, dzień, miesiąc, tydzień), 6 pól (sekunda, minuta, godzina, dzień, miesiąc, tydzień), aliasy makro (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), listy, zakresy, kroki oraz dodatnie i ujemne przesunięcia strefy czasowej.

## Przykład użycia

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Parsowanie 5-polowego wyrażenia cron dla dni roboczych (od poniedziałku do piątku o 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (czwartek).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Parsowanie 6-polowego wyrażenia z polem sekund oraz standardowych aliasów makro.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Planowanie na 29 lutego w roku przestępnym: przeskoczenie z 2024-02-29 o 4 lata do 2028-02-29.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Nieprawidłowe wyrażenia i przesunięcia strefy czasowej poza zakresem zwracają ustrukturyzowane błędy.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Opis interfejsu

- `CronExpr::parse`: parsuje 5- lub 6-polowe wyrażenia cron albo standardowe aliasy makro.
- `CronExpr::next_fire_sec`: na podstawie bazowego znacznika czasu Unix w sekundach oraz przesunięcia strefy czasowej (w zakresie `[-43200, 50400]` sekund) oblicza znacznik czasu następnego uruchomienia, ściśle większy od czasu bazowego.
- `Error` i `Result`: obejmują błędy składniowe wyrażenia lub pól `InvalidExpr` oraz błędy przesunięcia strefy czasowej poza zakresem `InvalidTz`.

## Zależności

- [thiserror](https://crates.io/crates/thiserror)
