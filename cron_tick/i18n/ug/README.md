# cron_tick

پۈتۈنلەي Rust دا يازىلغان، 5 مەيدانلىق ۋە 6 مەيدانلىق گىرېگورىيە تەقۋىمى cron ئىپادىسىنى تەھلىل قىلىش ۋە كېيىنكى قوزغىتىش ۋاقتىنى ھېسابلايدىغان كۇتۇپخانا.

ئېنىق گىرېگورىيە تەقۋىمى ھېساباتى ۋە بىت ماسكىسى ئارقىلىق ئىزدەش ئاساسىدا ئەمەلگە ئاشۇرۇلغان، سىرتقى ۋاقىت كۇتۇپخانىلىرى ۋە سانلىق مەلۇمات تەرەككۈتلىرىگە تايانمايدۇ. ئۆلچەملىك 5 مەيدان (مىنۇت، سائەت، كۈن، ئاي، ھەپتە)، 6 مەيدان (سېكۇنت، مىنۇت، سائەت، كۈن، ئاي، ھەپتە)، ماكرو ئالماشتۇرما نامى (`@yearly`، `@annually`، `@monthly`، `@weekly`، `@daily`، `@midnight`، `@hourly`)، تىزىم، دائىرە، قەدەم ۋە مۇسبەت-مەنپىي ۋاقىت رايونى يۆتكىلىشىنى قوللايدۇ.

## ئىشلىتىش مىسالى

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // 5 مەيدانلىق ئىش كۈنلىرىنىڭ ۋاقىت ئىپادىسىنى تەھلىل قىلىش (دۈشەنبىدىن جۈمىگىچە 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (پەيشەنبە).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // سېكۇنت مەيدانى بار 6 مەيدانلىق ئىپادە ۋە ئۆلچەملىك ماكرو ئالماشتۇرما نامىنى تەھلىل قىلىش.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // ئېشىك يىلنىڭ 2-ئاينىڭ 29-كۈنىدىكى پىلان 2024-02-29 دىن 4 يىل سەكرەپ 2028-02-29 غا ئۆتىدۇ.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // قانۇنسىز ئىپادە ۋە چېگرىدىن ئېشىپ كەتكەن ۋاقىت رايونى قۇرۇلمىلىق خاتالىق قايتۇرىدۇ.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## ئارايۈز چۈشەندۈرۈشى

- `CronExpr::parse`: 5 مەيدانلىق، 6 مەيدانلىق ياكى ئۆلچەملىك ماكرو ئالماشتۇرما نامىدىن ئىبارەت cron ئىپادىسىنى تەھلىل قىلىدۇ.
- `CronExpr::next_fire_sec`: ئاساسىي Unix سېكۇنت دەرىجىلىك زامان بەلگىسى ۋە ۋاقىت رايونى يۆتكىلىشى (`[-43200, 50400]` سېكۇنت) بويىچە، ئاساسىي ۋاقىتتىن قەتئىي چوڭ بولغان كېيىنكى قوزغىتىش زامان بەلگىسىنى ھېسابلايدۇ.
- `Error` ۋە `Result`: ئىپادە گرامماتىكىسى ياكى مەيدان چېگراسىدىن ئېشىپ كېتىش خاتالىقى `InvalidExpr` ۋە ۋاقىت رايونى يۆتكىلىشىنىڭ چېگراسىدىن ئېشىپ كېتىش خاتالىقى `InvalidTz` نى ئۆز ئىچىگە ئالىدۇ.

## تايانچلىق

- [thiserror](https://crates.io/crates/thiserror)
