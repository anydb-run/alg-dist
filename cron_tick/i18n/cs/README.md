# cron_tick

Knihovna v čistém Rustu pro analýzu 5- a 6-políčkových výrazů cronu podle gregoriánského kalendáře a výpočet příštího času spuštění.

Je založena na přesné gregoriánské kalendářní aritmetice a vyhledávání pomocí bitových masek, nevyžaduje žádné externí knihovny ani databázové komponenty. Podporuje standardní 5 políček (minuta, hodina, den, měsíc, týden), 6 políček (sekunda, minuta, hodina, den, měsíc, týden), makroaliasy (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), seznamy, rozsahy, kroky i kladné a záporné posuny časového pásma.

## Příklady použití

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Analýza 5-políčkového výrazu pro pracovní dny (pondělí až pátek v 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (čtvrtek).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Analýza 6-políčkového výrazu se sekundami a standardních makroaliasů.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Plán na 29. února přestupného roku: z 2024-02-29 přes 4 roky na 2028-02-29.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Neplatný výraz nebo časové pásmo mimo rozsah vrátí strukturovanou chybu.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Popis rozhraní

- `CronExpr::parse`: analyzuje 5-políčkové, 6-políčkové nebo standardní makroaliasové výrazy cronu.
- `CronExpr::next_fire_sec`: na základě referenčního časového razítka v sekundách Unixu a posunu časového pásma (`[-43200, 50400]` sekund) vypočítá časové razítko příštího spuštění, které je striktně větší než referenční čas.
- `Error` a `Result`: zahrnují chyby syntaxe výrazu nebo políček `InvalidExpr` a chyby posunu časového pásma mimo rozsah `InvalidTz`.

## Závislosti

- [thiserror](https://crates.io/crates/thiserror)
