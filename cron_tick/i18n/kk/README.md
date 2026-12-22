# cron_tick

Таза Rust тілінде жүзеге асырылған, 5 және 6 өрісті Григориан күнтізбесіне арналған cron өрнектерін талдау және келесі іске қосылу уақытын есептеу кітапханасы.

Григориан күнтізбесінің дәл арифметикасы мен биттік масканы іздеу әдістеріне негізделген, сыртқы уақыт кітапханаларына немесе дерекқор компоненттеріне тәуелді емес. Стандартты 5 өрісті (минут, сағат, күн, ай, апта), 6 өрісті (секунд, минут, сағат, күн, ай, апта), макронімдерді (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), тізімдерді, ауқымдарды, қадам мәндерін және оң-теріс уақыт белдеуі ауытқуларын қолдайды.

## Қолдану мысалы

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // 5 өрісті жұмыс күндеріне арналған уақыт өрнегін талдау (дүйсенбіден жұмаға дейін 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (бейсенбі).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Секунд өрісі бар 6 өрісті өрнекті және стандартты макронімдерді талдау.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Ұйытқылы жылдың 29 ақпанындағы жоспар 2024-02-29 күнінен 4 жылға секіріп, 2028-02-29 күніне ауысады.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Заңсыз өрнектер мен шектен тыс уақыт белдеулері құрылымдық қателіктерді қайтарады.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Интерфейс сипаттамасы

- `CronExpr::parse`: 5 өрісті, 6 өрісті немесе стандартты макронімді cron өрнегін талдайды.
- `CronExpr::next_fire_sec`: негізгі Unix секундтық тамғасы мен уақыт белдеуі ауытқуына (`[-43200, 50400]` секунд) сәйкес негізгі уақыттан қатаң түрде үлкен келесі іске қосылу тамғасын есептейді.
- `Error` және `Result`: өрнек синтаксисі немесе өрістердің шектен шығуына қатысты `InvalidExpr` қателіктерін, сондай-ақ уақыт белдеуі ауытқуының шектен шығуына қатысты `InvalidTz` қателіктерін қамтиды.

## Тәуелділіктер

- [thiserror](https://crates.io/crates/thiserror)
