# cron_tick

સંપૂર્ણ Rustમાં અમલ કરેલી 5-ફિલ્ડ અને 6-ફિલ્ડ ગ્રેગોરિયન કેલેન્ડર cron એક્સપ્રેશન પાર્સિંગ અને આગામી ટ્રિગર સમય ગણતરી માટેની લાઇબ્રેરી।

ચોકસાઈપૂર્વક ગ્રેગોરિયન કેલેન્ડર અંકગણિત અને બિટ-માસ્ક શોધ પર આધારિત અમલીકરણ, બાહ્ય સમય-લાઇબ્રેરી કે ડેટાબેસ ઘટકો પર નિર્ભર નથી। માનક 5-ફિલ્ડ (મિનિટ, કલાક, તારીખ, મહિનો, અઠવાડિયું), 6-ફિલ્ડ (સેકન્ડ, મિનિટ, કલાક, તારીખ, મહિનો, અઠવાડિયું), મેક્રો બિનામીઓ (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), યાદી, શ્રેણી, સ્ટેપ અને ધન-ઋણ ટાઇમઝોન ઑફસેટનું સમર્થન છે।

## ઉપયોગનું ઉદાહરણ

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // 5-ફિલ્ડ કાર્યદિવસ સમય-એક્સપ્રેશન પાર્સ કરો (સોમવારથી શુક્રવાર 09:30)।
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (ગુરુવાર)।
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // સેકન્ડ-ફિલ્ડવાળી 6-ફિલ્ડ એક્સપ્રેશન અને માનક મેક્રો બિનામીઓ પાર્સ કરો।
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // લીપ વર્ષની 29 ફેબ્રુઆરીની યોજના 2024-02-29થી 4 વર્ષની કૂદકે 2028-02-29 પર પહોંચે છે।
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // અમાન્ય એક્સપ્રેશન અને હદબહાર ટાઇમઝોન માટે સંરચિત ત્રુટિઓ પાછી ફરીએ છે।
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## ઇન્ટરફેસ વિવરણ

- `CronExpr::parse`: 5-ફિલ્ડ, 6-ફિલ્ડ કે માનક મેક્રો બિનામીવાળી cron એક્સપ્રેશન પાર્સ કરે છે।
- `CronExpr::next_fire_sec`: આધાર Unix સેકન્ડ-સ્તર ટાઇમસ્ટેમ્પ અને ટાઇમઝોન ઑફસેટ (`[-43200, 50400]` સેકન્ડ)ના આધારે, આધાર સમયથી કડક રીતે મોટો આગામી ટ્રિગર ટાઇમસ્ટેમ્પ ગણતરી કરે છે।
- `Error` અને `Result`: એક્સપ્રેશન સિન્ટેક્સ કે ફિલ્ડ હદબહાર ત્રુટિ `InvalidExpr` અને ટાઇમઝોન ઑફસેટ હદબહાર ત્રુટિ `InvalidTz`ને આવરી લે છે।

## નિર્ભરતાઓ

- [thiserror](https://crates.io/crates/thiserror)
