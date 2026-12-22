# cron_tick

පිරිසිදු Rust වලින් ක්‍රියාත්මක කළ 5 ක්ෂේත්‍ර සහ 6 ක්ෂේත්‍ර ග්‍රෙගෝරියානු cron ප්‍රකාශන විශ්ලේෂණය සහ ඊළඟ ක්‍රියාත්මක වීමේ කාලය ගණනය කිරීමේ පුස්තකාලයක්.

නිරවද්‍ය ග්‍රෙගෝරියානු දින දර්ශන ගණිතය සහ බිට්-මාස්කු සෙවුම් මත පදනම් වූ ක්‍රියාත්මක කිරීමක් වන අතර, බාහිර කාල පුස්තකාල හෝ දත්ත සමුදා සංරචක මත රඳා නොපවතී. සම්මත 5 ක්ෂේත්‍ර (විනාඩි, පැය, දින, මාස, සති දින), 6 ක්ෂේත්‍ර (තත්පර, විනාඩි, පැය, දින, මාස, සති දින), මැක්රෝ විකල්ප නාම (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), ලැයිස්තු, පරාස, පියවර සහ ධන/ඍණ කාල කලාප විස්ථාපන සඳහා සහාය ලබා දෙයි.

## භාවිත උදාහරණය

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // 5 ක්ෂේත්‍ර වැඩ දින නියමිත කාල ප්‍රකාශනයක් විශ්ලේෂණය කරයි (සඳුදා සිට සිකුරාදා දක්වා 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (බ්‍රහස්පතින්දා).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // තත්පර ක්ෂේත්‍රයක් සහිත 6 ක්ෂේත්‍ර ප්‍රකාශනයක් සහ සම්මත මැක්රෝ විකල්ප නාම විශ්ලේෂණය කරයි.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // අධිවර්ෂයේ පෙබරවාරි 29 දින සැලැස්ම 2024-02-29 සිට වසර 4ක් ඉදිරියට 2028-02-29 දක්වා පැන යයි.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // අවලංගු ප්‍රකාශන සහ සීමාවෙන් පිට කාල කලාප ව්‍යුහගත දෝෂ ආපසු ලබා දෙයි.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## අතුරුමුහුණත් විස්තර

- `CronExpr::parse`: 5 ක්ෂේත්‍ර, 6 ක්ෂේත්‍ර හෝ සම්මත මැක්රෝ විකල්ප නාම cron ප්‍රකාශන විශ්ලේෂණය කරයි.
- `CronExpr::next_fire_sec`: පදනම් Unix තත්පර මට්ටමේ ටයිම්ස්ටැම්පයක් සහ කාල කලාප විස්ථාපනයක් (`[-43200, 50400]` තත්පර) අනුව, පදනම් කාලයට වඩා නිශ්චිතව වැඩි ඊළඟ ක්‍රියාත්මක වීමේ ටයිම්ස්ටැම්පය ගණනය කරයි.
- `Error` සහ `Result`: ප්‍රකාශන වාක්‍ය වින්‍යාස හෝ ක්ෂේත්‍ර සීමා ඉක්මවා යාමේ දෝෂ `InvalidExpr` සහ කාල කලාප විස්ථාපන සීමා ඉක්මවා යාමේ දෝෂ `InvalidTz` ඇතුළත් කරයි.

## රඳාපැවැත්මුන්

- [thiserror](https://crates.io/crates/thiserror)
