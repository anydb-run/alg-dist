# cron_tick

Bibliothek zum Parsen von Cron-Ausdrücken mit 5 und 6 Feldern im gregorianischen Kalender und zur Berechnung des nächsten Auslösezeitpunkts, vollständig in Rust implementiert.

Implementiert auf Basis exakter gregorianischer Kalenderarithmetik und Bitmasken-Suche, ohne Abhängigkeit von externen Zeitbibliotheken oder Datenbankkomponenten. Unterstützt standardmäßige 5-Felder- (Minute, Stunde, Tag, Monat, Wochentag) und 6-Felder-Ausdrücke (Sekunde, Minute, Stunde, Tag, Monat, Wochentag), Makro-Aliase (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), Listen, Bereiche, Schrittweiten sowie positive und negative Zeitzonenverschiebungen.

## Anwendungsbeispiel

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Parst einen 5-Felder-Cron-Ausdruck für Werktage (Montag bis Freitag 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (Donnerstag).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Parst einen 6-Felder-Ausdruck mit Sekundenfeld und standardmäßige Makro-Aliase.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Ein Schaltjahr-Plan für den 29. Februar springt von 2024-02-29 über 4 Jahre auf 2028-02-29.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Ungültige Ausdrücke und außerhalb des zulässigen Bereichs liegende Zeitzonen geben strukturierte Fehler zurück.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Schnittstellenbeschreibung

- `CronExpr::parse`: Parst einen Cron-Ausdruck mit 5 oder 6 Feldern oder einen standardmäßigen Makro-Alias.
- `CronExpr::next_fire_sec`: Berechnet anhand eines Unix-Basiszeitstempels in Sekunden und einer Zeitzonenverschiebung (`[-43200, 50400]` Sekunden) den nächsten Auslösezeitstempel, der strikt größer als die Basiszeit ist.
- `Error` und `Result`: Umfassen `InvalidExpr` für Syntaxfehler im Ausdruck oder Feldüberschreitungen sowie `InvalidTz` für Zeitzonenverschiebungen außerhalb des zulässigen Bereichs.

## Abhängigkeiten

- [thiserror](https://crates.io/crates/thiserror)
