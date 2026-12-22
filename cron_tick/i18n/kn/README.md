# cron_tick

ಶುದ್ಧ Rustನಲ್ಲಿ ಅನುಷ್ಠಾನಗೊಳಿಸಲಾದ 5-ಫೀಲ್ಡ್ ಮತ್ತು 6-ಫೀಲ್ಡ್ ಗ್ರೆಗೋರಿಯನ್ ಕ್ಯಾಲೆಂಡರ್ cron ಅಭಿವ್ಯಕ್ತಿಗಳನ್ನು ವಿಶ್ಲೇಷಿಸುವ ಮತ್ತು ಮುಂದಿನ ಸಕ್ರಿಯೀಕರಣ ಸಮಯವನ್ನು ಲೆಕ್ಕಹಾಕುವ ಲೈಬ್ರರಿ.

ನಿಖರವಾದ ಗ್ರೆಗೋರಿಯನ್ ಕ್ಯಾಲೆಂಡರ್ ಅಂಕಿಅಂಶಗಳು ಮತ್ತು ಬಿಟ್-ಮಾಸ್ಕ್ ಹುಡುಕಾಟದ ಮೇಲೆ ಆಧಾರಿತವಾಗಿ ಅನುಷ್ಠಾನಗೊಳಿಸಲಾಗಿದ್ದು, ಹೊರಗಿನ ಸಮಯ ಲೈಬ್ರರಿಗಳು ಅಥವಾ ಡೇಟಾಬೇಸ್ ಘಟಕಗಳನ್ನು ಅವಲಂಬಿಸುವುದಿಲ್ಲ. ಪ್ರಮಾಣಿತ 5-ಫೀಲ್ಡ್‌ಗಳು (ನಿಮಿಷ, ಗಂಟೆ, ದಿನ, ತಿಂಗಳು, ವಾರ), 6-ಫೀಲ್ಡ್‌ಗಳು (ಸೆಕೆಂಡ್, ನಿಮಿಷ, ಗಂಟೆ, ದಿನ, ತಿಂಗಳು, ವಾರ), ಮ್ಯಾಕ್ರೋ ಪರ್ಯಾಯನಾಮಗಳು (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), ಪಟ್ಟಿಗಳು, ವ್ಯಾಪ್ತಿಗಳು, ಹೆಜ್ಜೆಗಳು ಮತ್ತು ಧನಾತ್ಮಕ/ಋಣಾತ್ಮಕ ಸಮಯವಲಯ ವಿಚಲನಗಳನ್ನು ಬೆಂಬಲಿಸುತ್ತದೆ.

## ಬಳಕೆಯ ಉದಾಹರಣೆ

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // 5-ಫೀಲ್ಡ್ ಕಾರ್ಯದಿನದ ಸಮಯ-ನಿರ್ಧಾರಿತ ಅಭಿವ್ಯಕ್ತಿಯನ್ನು ವಿಶ್ಲೇಷಿಸಿ (ಸೋಮವಾರದಿಂದ ಶುಕ್ರವಾರದವರೆಗೆ 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (ಗುರುವಾರ).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // ಸೆಕೆಂಡ್ ಫೀಲ್ಡ್ ಮತ್ತು ಪ್ರಮಾಣಿತ ಮ್ಯಾಕ್ರೋ ಪರ್ಯಾಯನಾಮಗಳನ್ನು ಒಳಗೊಂಡ 6-ಫೀಲ್ಡ್ ಅಭಿವ್ಯಕ್ತಿಯನ್ನು ವಿಶ್ಲೇಷಿಸಿ.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // ಉರುಳು ವರ್ಷದ ಫೆಬ್ರವರಿ 29ರಂದು, 2024-02-29ರಿಂದ 4 ವರ್ಷಗಳನ್ನು ದಾಟಿ 2028-02-29ಕ್ಕೆ ಜಿಗಿಯುವ ಯೋಜನೆ.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // ಅಕ್ರಮ ಅಭಿವ್ಯಕ್ತಿಗಳು ಮತ್ತು ವ್ಯಾಪ್ತಿಮಿತಿ ಮೀರಿದ ಸಮಯವಲಯಗಳು ರಚಿತ ದೋಷಗಳನ್ನು ಹಿಂತಿರುಗಿಸುತ್ತವೆ.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## ಇಂಟರ್‌ಫೇಸ್ ವಿವರಣೆ

- `CronExpr::parse`: 5-ಫೀಲ್ಡ್, 6-ಫೀಲ್ಡ್ ಅಥವಾ ಪ್ರಮಾಣಿತ ಮ್ಯಾಕ್ರೋ ಪರ್ಯಾಯನಾಮ cron ಅಭಿವ್ಯಕ್ತಿಗಳನ್ನು ವಿಶ್ಲೇಷಿಸುತ್ತದೆ.
- `CronExpr::next_fire_sec`: ಆಧಾರ Unix ಸೆಕೆಂಡ್-ಮಟ್ಟದ ಟೈಮ್‌ಸ್ಟ್ಯಾಂಪ್ ಮತ್ತು ಸಮಯವಲಯ ವಿಚಲನ (`[-43200, 50400]` ಸೆಕೆಂಡ್) ಆಧರಿಸಿ, ಆಧಾರ ಸಮಯಕ್ಕಿಂತ ನಿಖರವಾಗಿ ಹೆಚ್ಚಿನ ಮುಂದಿನ ಸಕ್ರಿಯೀಕರಣ ಟೈಮ್‌ಸ್ಟ್ಯಾಂಪ್ ಅನ್ನು ಲೆಕ್ಕಹಾಕುತ್ತದೆ.
- `Error` ಮತ್ತು `Result`: ಅಭಿವ್ಯಕ್ತಿಯ ಸಿಂಟ್ಯಾಕ್ಸ್ ಅಥವಾ ಫೀಲ್ಡ್ ವ್ಯಾಪ್ತಿಮಿತಿ ದೋಷಗಳಾದ `InvalidExpr` ಮತ್ತು ಸಮಯವಲಯ ವಿಚಲನ ವ್ಯಾಪ್ತಿಮಿತಿ ದೋಷಗಳಾದ `InvalidTz` ಅನ್ನು ಒಳಗೊಂಡಿವೆ.

## ಅವಲಂಬನೆಗಳು

- [thiserror](https://crates.io/crates/thiserror)
