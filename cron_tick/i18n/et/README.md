# cron_tick

Puhtalt Rustis rakendatud 5- ja 6-väljaline Gregoriuse kalendri cron-avaldiste analüüsija ning järgmise käivitumise aja arvutaja.

Tugineb täpsele Gregoriuse kalendriarvutusele ja bitimaskipõhisele otsingule, ilma et oleks sõltuvuses välistest ajaraamatukogudest või andmebaasikomponentidest. Toetab standardseid 5 välja (minut, tund, päev, kuu, nädal), 6 välja (sekund, minut, tund, päev, kuu, nädal), makroaliasesid (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), nimekirju, vahemikke, samme ning positiivseid ja negatiivseid ajavööndi nihkeid.

## Kasutusnäide

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Analüüsi 5-väljaline tööpäevade ajastusavaldis (esmaspäevast reedeni kell 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (neljapäev).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Analüüsi 6-väljaline avaldis sekundiga ning standardseid makroaliasesid.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Liigaastal 29. veebruaril kavandatud ajastus hüppab 2024-02-29-st 4 aasta võrra otse 2028-02-29-ni.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Ebakehtivad avaldised ja piiridest väljuvad ajavööndid tagastavad struktureeritud vea.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Liidesed

- `CronExpr::parse`: analüüsib 5-väljalisi või 6-väljalisi cron-avaldisi ning standardseid makroaliasesid.
- `CronExpr::next_fire_sec`: arvutab alusajast (Unixi sekundites) ja ajavööndi nihkest (`[-43200, 50400]` sekundit) lähtudes järgmise alusajast rangelt hilisema käivitumise ajatempli.
- `Error` ja `Result`: hõlmavad avaldise süntaksi või väljade piiridest väljumise vigu `InvalidExpr` ning ajavööndi nihke piiridest väljumise vigu `InvalidTz`.

## Sõltuvused

- [thiserror](https://crates.io/crates/thiserror)
