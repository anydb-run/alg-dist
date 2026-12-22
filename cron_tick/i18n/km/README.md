# cron_tick

បណ្ណាល័យសម្រាប់វិភាគកន្សោម cron ប្រតិទិនក្រេកោរៀន 5 វាល និង 6 វាល ព្រមទាំងគណនាពេលវេលាបញ្ចេញលើកក្រោយ ដោយសរសេរជា Rust សុទ្ធ។

ផ្អែកលើគណិតវិទ្យាប្រតិទិនក្រេកោរៀនដែលមានភាពត្រឹមត្រូវ និងការស្វែងរកដោយប្រើម៉ាស់ប៊ីត មិនពឹងផ្អែកលើបណ្ណាល័យពេលវេលា ឬសមាសភាគមូលដ្ឋានទិន្នន័យខាងក្រៅឡើយ។ គាំទ្រ 5 វាលស្តង់ដារ (នាទី, ម៉ោង, ថ្ងៃ, ខែ, សប្តាហ៍), 6 វាល (វិនាទី, នាទី, ម៉ោង, ថ្ងៃ, ខែ, សប្តាហ៍), ឈ្មោះហៅក្រៅម៉ាក្រូ (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), បញ្ជី, ដែន, ជំហាន និងការផ្លាស់ប្តូរតំបន់ពេលវេលាវិជ្ជមាននិងអវិជ្ជមាន។

## ឧទាហរណ៍ប្រើប្រាស់

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // វិភាគកន្សោមកំណត់ពេលវេលាថ្ងៃធ្វើការ 5 វាល (ពីថ្ងៃចន្ទដល់ថ្ងៃសុក្រ ម៉ោង 09:30)។
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (ថ្ងៃព្រហស្បតិ៍)។
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // វិភាគកន្សោម 6 វាលដែលមានវាលវិនាទី និងឈ្មោះហៅក្រៅម៉ាក្រូស្តង់ដារ។
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // ក្នុងឆ្នាំលីប ថ្ងៃទី 29 ខែកុម្ភៈ គ្រោងពី 2024-02-29 ឆ្លងកាត់ 4 ឆ្នាំទៅ 2028-02-29។
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // កន្សោមមិនត្រឹមត្រូវ និងតំបន់ពេលវេលាហួសដែន នឹងបង្ហាញកំហុសដែលមានរចនាសម្ព័ន្ធ។
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## ពិពណ៌នាអន្តរកម្ម

- `CronExpr::parse`៖ វិភាគកន្សោម cron 5 វាល, 6 វាល ឬឈ្មោះហៅក្រៅម៉ាក្រូស្តង់ដារ។
- `CronExpr::next_fire_sec`៖ គណនាត្រីមាសពេលវេលាបញ្ចេញលើកក្រោយដែលធំជាងពេលវេលាមូលដ្ឋានយ៉ាងតឹងរឹង ដោយផ្អែកលើត្រីមាសពេលវេលា Unix កម្រិតវិនាទី និងការផ្លាស់ប្តូរតំបន់ពេលវេលា (`[-43200, 50400]` វិនាទី)។
- `Error` និង `Result`៖ រួមមានកំហុសស្ថានភាពកន្សោម ឬវាលហួសដែន `InvalidExpr` និងកំហុសការផ្លាស់ប្តូរតំបន់ពេលវេលាហួសដែន `InvalidTz`។

## ភាពអាស្រ័យ

- [thiserror](https://crates.io/crates/thiserror)
