# cron_tick

Bibliothèque d'analyse d'expressions cron grégoriennes à 5 et 6 champs et de calcul de la prochaine date de déclenchement, implémentée en Rust pur.

Implémentée sur une arithmétique calendaire grégorienne exacte et une recherche par masques de bits, sans dépendance à une bibliothèque temporelle externe ni à des composants de base de données. Prend en charge les champs standard à 5 positions (minute, heure, jour, mois, jour de la semaine), à 6 positions (seconde, minute, heure, jour, mois, jour de la semaine), les alias macro (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), les listes, les plages, les pas et les décalages de fuseau horaire positifs ou négatifs.

## Exemple d'utilisation

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Analyse une expression planifiée de jours ouvrés à 5 champs (du lundi au vendredi 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (jeudi).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Analyse une expression à 6 champs avec champ des secondes et les alias de macro standard.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // La planification du 29 février d'une année bissextile passe de 2024-02-29 à 2028-02-29, avec un saut de 4 ans.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Une expression invalide ou un fuseau horaire hors limites renvoie une erreur structurée.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Description de l'interface

- `CronExpr::parse` : analyse une expression cron à 5 champs, à 6 champs ou un alias de macro standard.
- `CronExpr::next_fire_sec` : calcule le prochain horodatage de déclenchement strictement supérieur à l'heure de référence, à partir d'un horodatage Unix de référence en secondes et d'un décalage de fuseau horaire (`[-43200, 50400]` secondes).
- `Error` et `Result` : couvrent l'erreur de syntaxe d'expression ou de dépassement de champ `InvalidExpr` et l'erreur de dépassement de décalage de fuseau horaire `InvalidTz`.

## Dépendances

- [thiserror](https://crates.io/crates/thiserror)
