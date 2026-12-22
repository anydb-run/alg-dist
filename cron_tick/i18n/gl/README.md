# cron_tick

Biblioteca en Rust puro para analizar expresións cron do calendario gregoriano de 5 e 6 campos e calcular a seguinte hora de activación.

Baseada nunha aritmética calendaria gregoriana precisa e na recuperación mediante máscaras de bits, non depende de bibliotecas externas de tempo nin de compoñentes de base de datos. Admite os 5 campos estándar (minuto, hora, día, mes e semana), 6 campos (segundo, minuto, hora, día, mes e semana), alias de macros (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), listas, rangos, incrementos e desprazamentos horarios positivos e negativos.

## Exemplos de uso

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Analiza unha expresión cron de 5 campos para días laborables (de luns a venres ás 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (xoves).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Analiza unha expresión de 6 campos con campo de segundos e alias de macros estándar.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Unha tarefa programada para o 29 de febreiro dun ano bisesto salta desde 2024-02-29 ata 2028-02-29, abranguendo 4 anos.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // As expresións non válidas e os desprazamentos horarios fóra do intervalo devolven erros estruturados.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Descrición da interface

- `CronExpr::parse`: analisa expresións cron de 5 ou 6 campos, ou ben alias de macros estándar.
- `CronExpr::next_fire_sec`: calcula, a partir dunha marca temporal de referencia en segundos Unix e dun desprazamento horario (`[-43200, 50400]` segundos), a seguinte marca temporal de activación estritamente posterior á de referencia.
- `Error` e `Result`: abranguen erros de sintaxe da expresión ou de campos fóra de rango `InvalidExpr`, así como erros de desprazamento horario fóra de rango `InvalidTz`.

## Dependencias

- [thiserror](https://crates.io/crates/thiserror)
