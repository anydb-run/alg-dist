# cron_tick

தூய Rust-இல் செயல்படுத்தப்பட்ட 5 புலம் மற்றும் 6 புலம் கிரிகோரியன் அலுவரி cron கோட்பாடு பகுப்பாய்வும் அடுத்த துடிப்பு நேரம் கணக்கீட்டு நூலகமும்.

துல்லியமான கிரிகோரியன் காலண்டர் கணிதம் மற்றும் பிட் மாஸ்க் தேடல் அடிப்படையில் செயல்படுத்தப்பட்டுள்ளது; வெளிப்புற நேர நூலகங்கள் அல்லது தரவுத்தள உறுப்புகளைச் சார்ந்ததல்ல. தர 5 புலங்கள் (நிமிடம், மணிநேரம், நாள், மாதம், வாரம்), 6 புலங்கள் (வினாடி, நிமிடம், மணிநேரம், நாள், மாதம், வாரம்), மேக்ரோ மாறுபெயர்கள் (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), பட்டியல்கள், வரம்புகள், படிகள் மற்றும் நேர்/எதிர் சமய மண்டல விலகல்களை ஆதரிக்கிறது.

## பயன்பாட்டு எடுத்துக்காட்டுகள்

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // 5 புல வார நாள் டைமர் கோட்பாட்டை (திங்கள் முதல் வியாழன் வரை 09:30) பகுப்பாய்வு.
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (வியாழன்).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // வினாடி புலம் கொண்ட 6 புல கோட்பாடு மற்றும் தர மேக்ரோ வேறுபெயர்களை பகுப்பாய்வு.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // நெட்டாண்டு 2-ம் மாதம் 29-ம் நாள் திட்டம் 2024-02-29-இலிருந்து 4 ஆண்டு தள்ளி 2028-02-29-க்கு செல்கிறது.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // அசட்டை கோட்பாடுகள் மற்றும் எல்லை கடந்த சமய மண்டலங்கள் கட்டமைப்பு பிழைகளை திருப்புகின்றன.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## இடைமுக விவரக்குறிப்பு

- `CronExpr::parse`: 5 புலம், 6 புலம் அல்லது தர மேக்ரோ வேறுபெயர் cron கோட்பாடுகளை பகுப்பாய்வு.
- `CronExpr::next_fire_sec`: அடிப்புடை Unix வினாடி-மட்ட நேர அடையாளம் மற்றும் சமய மண்டல வேறுபாடு (`[-43200, 50400]` வினாடிகள்) அடிப்படையில் அடிப்புடை நேரத்தை விட கண்டிப்பாக அதிகமான அடுத்த துடிப்பு நேர அடையாளத்தை கணக்கிடுகிறது.
- `Error` மற்றும் `Result`: கோட்பாட்டு வாக்கிய அல்லது புல எல்லை மீறல் பிழை `InvalidExpr` மற்றும் சமய மண்டல விலகல் எல்லை மீறல் பிழை `InvalidTz` ஆகியவற்றை உள்ளடக்குகின்றன.

## சார்புகள்

- [thiserror](https://crates.io/crates/thiserror)
