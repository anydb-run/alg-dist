# cron_tick

Biblioteca de análisis de expresiones cron de calendario gregoriano de 5 y 6 campos y cálculo del próximo tiempo de activación, implementada íntegramente en Rust.

Implementada mediante aritmética exacta del calendario gregoriano y búsqueda por máscaras de bits, sin dependencia de bibliotecas externas de tiempo ni componentes de base de datos. Admite campos estándar de 5 (minutos, horas, día, mes, día de la semana), campos de 6 (segundos, minutos, horas, día, mes, día de la semana), alias macro (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), listas, intervalos, pasos y desplazamientos de zona horaria positivos y negativos.

## Ejemplo de uso

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Analiza una expresión cron de 5 campos para días hábiles (lunes a viernes 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (jueves).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Analiza una expresión de 6 campos con campo de segundos y alias macro estándar.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Una planificación para el 29 de febrero de año bisierto salta 4 años desde 2024-02-29 hasta 2028-02-29.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Las expresiones inválidas y las zonas horarias fuera de rango devuelven errores estructurados.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Descripción de la interfaz

- `CronExpr::parse`: analiza expresiones cron de 5 campos, 6 campos o alias macro estándar.
- `CronExpr::next_fire_sec`: calcula el próximo sello de tiempo de activación estrictamente posterior al tiempo de referencia, a partir de un sello de tiempo Unix en segundos y un desplazamiento de zona horaria (`[-43200, 50400]` segundos).
- `Error` y `Result`: cubren el error de sintaxis de expresión o campo fuera de rango `InvalidExpr` y el error de desplazamiento de zona horaria fuera de rango `InvalidTz`.

## Dependencias

- [thiserror](https://crates.io/crates/thiserror)
