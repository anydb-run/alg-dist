# cron_tick

Biblioteko plene realigita en Rust por analizi 5-kampajn kaj 6-kampajn Gregoriajn cron-esprimojn kaj kalkuli la sekvan ekagotempon.

Realigita surbaze de preciza gregoria kalendara aritmetiko kaj serĉado per bitaj maskoj, sen dependeco de eksteraj tempobibliotekoj aŭ datumbazaj komponantoj. Ĝi subtenas la normajn 5 kampojn (minuto, horo, tago, monato, semajno), 6 kampojn (sekundo, minuto, horo, tago, monato, semajno), makroaliasojn (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), listojn, intervalojn, paŝojn kaj pozitivajn kaj negativajn tempozonajn deŝovojn.

## Ekzemplo de uzo

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Analizi 5-kampan cron-esprimon por labortagoj (de lundo ĝis vendredo je 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (ĵaŭdo).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Analizi 6-kampan esprimon kun sekundkampo kaj normajn makroaliasojn.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // La plano por la 29-a de februaro en superjaro saltas de 2024-02-29 post 4 jaroj al 2028-02-29.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Nevalidaj esprimoj kaj tempozonoj ekster la permesata intervalo revenigas strukturitajn erarojn.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Priskribo de la interfaco

- `CronExpr::parse`: Analizas 5-kampan, 6-kampan aŭ norman makroaliasan cron-esprimon.
- `CronExpr::next_fire_sec`: Kalkulas, surbaze de referenca Unix-tempomarko je sekundnivelo kaj tempozona deŝovo (`[-43200, 50400]` sekundoj), la sekvan ekagadan tempomarkon, kiu estas strikte pli granda ol la referenca tempo.
- `Error` kaj `Result`: Kovras erarojn pri esprimsintakso aŭ kampolimoj `InvalidExpr` kaj erarojn pri tempozona deŝovo ekster la permesata intervalo `InvalidTz`.

## Dependoj

- [thiserror](https://crates.io/crates/thiserror)
