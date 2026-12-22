# cron_tick

Kitabu kilichojengwa kwa Rust pekee cha kutafsiri usemi wa cron wa kalenda ya Gregorian wenye viwanja 5 na 6, na kukokotoa wakati wa kuanzisha ujao.

Inaletwa kwenya hesabu sahihi za kalenda ya Gregorian na utafutaji kwa utando wa biti, isitegemei maktaba za nje za wakati wala vipengele vya hifadhidata. Inaiunga mkono viwanja 5 vya kawaida (dakika, saa, siku, mwezi, wiki), viwanja 6 (sekunde, dakika, saa, siku, mwezi, wiki), majina ya kifupi ya makro (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), orodha, masafa, hatua, na uhamisho chanya na hasi wa eneo la wakati.

## Mfano wa Matumizi

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Tafsiri usemi wa cron wa viwanja 5 wa siku za kazi (Jumatatu hadi Ijumaa 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (Alhamisi).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Tafsiri usemi wa viwanja 6 wenye kiwanja cha sekunde pamoja na majina ya kifupi ya makro ya kawaida.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Siku ya 29 ya Februari mwaka wa ziada: mpango unapaswa kuruka kutoka 2024-02-29 kwenda 2028-02-29 kwa miaka 4.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Usemi usio halali na eneo la wakati lililozidi kikomo hurejesha hitilafu iliyopangwa.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Maelezo ya Kiolesura

- `CronExpr::parse`: Hutafsiri usemi wa cron wa viwanja 5, viwanja 6, au jina la kifupi la makro la kawaida.
- `CronExpr::next_fire_sec`: Kutokana na muhuri wa msingi wa Unix kiwango cha sekunde na uhamisho wa eneo la wakati (`[-43200, 50400]` sekunde), hukokotoa muhuri wa wakati wa kuanzisha ujao ambao ni mkubwa haswa kuliko wakati wa msingi.
- `Error` na `Result`: Inajumuisha makosa ya sintaks ya usemi au kupita kikomo cha uga `InvalidExpr` na makosa ya kupita kikomo cha uhamisho wa eneo la wakati `InvalidTz`.

## Utegemezi

- [thiserror](https://crates.io/crates/thiserror)
