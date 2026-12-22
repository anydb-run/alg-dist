# cron_tick

Таза Rust тилинде ишке ашырылган, 5 талаалык жана 6 талаалык Григориан календардык cron туюлтмаларын талдоо жана кийинки иштөө убактысын эсептөө китепканасы.

Так Григориан календарынын арифметикасына жана биттик маска менен издөөгө негизделген, сырткы убакыт китепканаларына жана маалыматтар базасынын компоненттерине көз каранды эмес. Стандарттуу 5 талааны (мүнөт, саат, күн, ай, жума күнү), 6 талааны (секунда, мүнөт, саат, күн, ай, жума күнү), макро алиастарды (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), тизмелерди, диапазондорду, кадамдарды жана оң жана терс убакыт тилкесинин жылышууларын колдойт.

## Колдонуу мисалы

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // 5 талаалык жумуш күндөрүндөгү убакыт туюлтмасын талдоо (дүйшөмбүдөн жумага чейин 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC（бейшемби）.
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Секунда талаасы бар 6 талаалык туюлтманы жана стандарттуу макро алиастарды талдоо.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Секирик жылдын 29-февралындагы план 2024-02-29дан 4 жыл ашып, 2028-02-29га секирет.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Жараксыз туюлтмалар жана чектен ашкан убакыт тилкелери структураланган катаны кайтарат.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Интерфейс сүрөттөмөсү

- `CronExpr::parse`: 5 талаалык, 6 талаалык же стандарттуу макро алиастар түрүндөгү cron туюлтмасын талдайт.
- `CronExpr::next_fire_sec`: базалык Unix секундалык убакыт белгисине жана убакыт тилкесинин жылышуусуна (`[-43200, 50400]` секунд) таянып, базалык убакыттан так чоң болгон кийинки иштөө убакыт белгисин эсептейт.
- `Error` жана `Result`: туюлтманын синтаксисиндеги же талаалардын чектен ашкан катасы `InvalidExpr` жана убакыт тилкесинин жылышуусу чектен ашкан ката `InvalidTz` камтыйт.

## Көз карандылыктар

- [thiserror](https://crates.io/crates/thiserror)
