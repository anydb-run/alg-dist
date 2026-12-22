# cron_tick

በRust ብቻ የተጻፈ፣ 5 እና 6 ሜዳዎች ያሏቸውን የግሪጎሪያን ክሮን አገላለጾች የሚተነትንና የሚቀጥለውን የማታየት ጊዜ የሚያሰላ ላይብረሪ።

በትክክለኛ የግሪጎሪያን የቀን መቁጠሪያ ስሌትና በቢት ማስክ ፍለጋ ላይ የተመሠረተ ሲሆን፣ የውጭ የጊዜ ላይብረሪዎችን ወይም የዳታቤዝ ክፍሎችን አይጠይቅም። መደበኛ 5 ሜዳዎችን (ደቂቃ፣ ሰዓት፣ ቀን፣ ወር፣ ሳምንት)፣ 6 ሜዳዎችን (ሰከንድ፣ ደቂቃ፣ ሰዓት፣ ቀን፣ ወር፣ ሳምንት)፣ ማክሮ ማስታወሻዎችን (`@yearly`፣ `@annually`፣ `@monthly`፣ `@weekly`፣ `@daily`፣ `@midnight`፣ `@hourly`)፣ ዝርዝሮችን፣ ክልሎችን፣ የእርምጃ መጠኖችን እና አዎንታዊና አሉታዊ የጊዜ ዞን ማፈናቀሎችን ይደግፋል።

## የአጠቃቀም ምሳሌ

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // 5 ሜዳዎች ያላቸውን የሥራ ቀናት የፕሮግራም አገላለጽ ይተነትኑ (ከሰኞ እስከ ዓርብ 09:30)።
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (ሐሙስ)።
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // ሰከንድ ሜዳ ያለውን 6 ሜዳዎች ያላቸውን አገላለጽ እና መደበኛ ማክሮ ማስታወሻዎች ይተነትኑ።
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // በ29 ፌብሩዋሪ የሚደርስበትን ወር የሚያክል ዓመት 2024-02-29 ከ4 ዓመታት ወደ 2028-02-29 ይዘልቃል።
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // ሕገ-ወጥ አገላለጾችና ከወሰን ውጭ ያሉ የጊዜ ዞኖች የተደራጀ ስህተት ይመልሳሉ።
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## የመገናኛ መግለጫ

- `CronExpr::parse`፦ 5 ሜዳ፣ 6 ሜዳ ወይም መደበኛ ማክሮ ማስታወሻ ያላቸውን የክሮን አገላለጾች ይተነትናል።
- `CronExpr::next_fire_sec`፦ ከመሠረታዊው የUnix ሰከንድ ታምፕ እና ከጊዜ ዞን ማፈናቀል (`[-43200, 50400]` ሰከንድ) በመነሳት፣ ከመሠረታዊው ጊዜ በጥብቅ የሚበልጥ የሚቀጥለውን የማታየት ታምፕ ያሰላል።
- `Error` እና `Result`፦ የአገላለጽ ስነ-ም�

## ጥገኝነቶች

- [thiserror](https://crates.io/crates/thiserror)
