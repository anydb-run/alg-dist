# cron_tick

Safa, framkvæmd í hreinu Rust, sem greinir Gregerska cron-útreiðslur með 5 eða 6 sviðum og reiknar næsta virkjunartíma.

Byggir á nákvæmri Gregersku dagsetningareikningi og leit með bitumásku, án að treysta á ytri tímabækur eða gagnagrunnsþætti. Styður staðlaðar 5 svið (mínútur, klukkustundir, dagar, mánuði, vikur), 6 svið (sekúndur, mínútur, klukkustundir, dagar, mánuði, vikur), makrónöfn (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), lista, bil, skref og jákvæðar og neikvæðar tímabeltishliðrun.

## Dæmi um notkun

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Greina 5 sviða cron-útreiðslu fyrir virki daga (mánudag til föstudag kl. 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (fimmtudagur).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Greina 6 sviða útreiðslu með sekúndasviði og staðlaðar makrónöfn.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Á skrikaári er 29. febrúar áætlað til að stokka frá 2024-02-29 um 4 ár til 2028-02-29.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Ógildar útreiðslur og tímabeltishliðrun sem fer út fyrir mörk skila skipulögðum villum.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Lýsing á viðmóti

- `CronExpr::parse`: Greinir cron-útreiðslur með 5 eða 6 sviðum eða staðlaðar makrónöfn.
- `CronExpr::next_fire_sec`: Reiknar næsta virkjunartíma (stranglega stærra en viðmiðunartími) út frá Unix-sekúndatímameðlendum og tímabeltishliðrun (`[-43200, 50400]` sek).
- `Error` og `Result`: Fela í sér villur vegna setningarfræði útreiðslu eða sviðs út fyrir mörk (`InvalidExpr`) og tímabeltishliðrun út fyrir mörk (`InvalidTz`).

## Háðanir

- [thiserror](https://crates.io/crates/thiserror)
