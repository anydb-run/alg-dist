# cron_tick

Biblioteca em Rust puro para analisar expressões cron do calendário gregoriano de 5 e 6 campos e calcular o próximo horário de execução.

Baseada em aritmética precisa do calendário gregoriano e em recuperação por máscara de bits, sem depender de bibliotecas de tempo externas ou componentes de banco de dados. Suporta os 5 campos padrão (minuto, hora, dia, mês, semana), os 6 campos (segundo, minuto, hora, dia, mês, semana), alias de macros (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), listas, intervalos, incrementos e desvios horários positivos e negativos.

## Exemplos de uso

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Analisa uma expressão cron de 5 campos para dias úteis (de segunda a sexta, às 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (quinta-feira).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Analisa uma expressão de 6 campos com segundos e alias de macros padrão.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Em ano bissexto, um agendamento para 29 de fevereiro de 2024 salta 4 anos para 2028-02-29.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Expressões inválidas e fusos horários fora do intervalo retornam erros estruturados.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Documentação da API

- `CronExpr::parse`: analisa expressões cron de 5 ou 6 campos, ou alias de macros padrão.
- `CronExpr::next_fire_sec`: calcula o timestamp do próximo horário de execução, estritamente posterior ao tempo de referência, com base em um timestamp Unix em segundos e em um desvio de fuso horário (intervalo de `[-43200, 50400]` segundos).
- `Error` e `Result`: abrangem erros de sintaxe da expressão ou de campo fora do intervalo (`InvalidExpr`) e erros de desvio de fuso horário fora do intervalo (`InvalidTz`).

## Dependências

- [thiserror](https://crates.io/crates/thiserror)
