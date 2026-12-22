# cron_tick

ଶୁଦ୍ଧ Rustରେ କାର୍ଯ୍ୟାନ୍ୱିତ 5-ଫିଲ୍ଡ ଓ 6-ଫିଲ୍ଡ ଗ୍ରେଗୋରିଆନ୍ କ୍ୟାଲେଣ୍ଡର୍ cron ଏକ୍ସପରେସନ୍ ପାର୍ସିଂ ଏବଂ ପରବର୍ତ୍ତୀ ଟ୍ରିଗର୍ ସମୟ ଗଣନା ଲାଇବ୍ରେରି।

ସଠିକ୍ ଗ୍ରେଗୋରିଆନ୍ କ୍ୟାଲେଣ୍ଡର୍ ଗଣନା ଓ ବିଟ୍-ମାସ୍କ ଖୋଜା ଆଧାରରେ କାର୍ଯ୍ୟାନ୍ୱିତ, ବାହ୍ୟ ସମୟ ଲାଇବ୍ରେରି କିମ୍ବା ଡାଟାବେସ୍ ଘଟକ ଉପରେ ନିର୍ଭରଶୀଳ ନୁହେଁ। ମାନକ 5-ଫିଲ୍ଡ (ମିନିଟ୍, ଘଣ୍ଟା, ଦିନ, ମାସ, ସପ୍ତାହ), 6-ଫିଲ୍ଡ (ସେକେଣ୍ଡ, ମିନିଟ୍, ଘଣ୍ଟା, ଦିନ, ମାସ, ସପ୍ତାହ), ମ୍ୟାକ୍ରୋ ଆଲିଆସ୍ (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), ତାଲିକା, ପରିସର, ଇଣ୍ଟରଭାଲ୍ ଏବଂ ଧନାତ୍ମକ ଓ ଋଣାତ୍ମକ ଟାଇମ୍‌ଜୋନ୍ ଅଫସେଟ୍‌କୁ ସମର୍ଥନ କରେ।

## ବ୍ୟବହାର ଉଦାହରଣ

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // 5-ଫିଲ୍ଡ କାର୍ଯ୍ୟଦିନ ସମୟ ନିର୍ଦ୍ଦେଶକୁ ପାର୍ସ କରନ୍ତୁ (ସୋମବାରରୁ ଶୁକ୍ରବାର 09:30)।
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (ବ୍ରହସ୍ପତିବାର)।
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // ସେକେଣ୍ଡ ଫିଲ୍ଡ ଥିବା 6-ଫିଲ୍ଡ ଏକ୍ସପରେସନ୍ ଏବଂ ମାନକ ମ୍ୟାକ୍ରୋ ଆଲିଆସ୍‌କୁ ପାର୍ସ କରନ୍ତୁ।
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // ଅଧିବର୍ଷର ଫେବ୍ରୁଆରୀ 29 ତାରିଖ ପାଇଁ ଯୋଜନା 2024-02-29ରୁ 4 ବର୍ଷ ଛାଡ଼ି 2028-02-29କୁ ଯାଏ।
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // ଅବୈଧ ଏକ୍ସପରେସନ୍ ଓ ସୀମାବହିର୍ଭୂତ ଟାଇମ୍‌ଜୋନ୍ ପାଇଁ ଗଠିତ ତ୍ରୁଟି ଫେରାଏ।
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## ଇଣ୍ଟରଫେସ୍ ବିବରଣୀ

- `CronExpr::parse`: 5-ଫିଲ୍ଡ, 6-ଫିଲ୍ଡ କିମ୍ବା ମାନକ ମ୍ୟାକ୍ରୋ ଆଲିଆସ୍ cron ଏକ୍ସପରେସନ୍‌କୁ ପାର୍ସ କରେ।
- `CronExpr::next_fire_sec`: ଆଧାର Unix ସେକେଣ୍ଡ-ସ୍ତରୀୟ ଟାଇମ୍‌ଷ୍ଟାମ୍ପ ଏବଂ ଟାଇମ୍‌ଜୋନ୍ ଅଫସେଟ୍ (`[-43200, 50400]` ସେକେଣ୍ଡ) ଆଧାରରେ ଆଧାର ସମୟଠାରୁ କଠୋର ଭାବେ ଅଧିକ ପରବର୍ତ୍ତୀ ଟ୍ରିଗର୍ ଟାଇମ୍‌ଷ୍ଟାମ୍ପ ଗଣନା କରେ।
- `Error` ଏବଂ `Result`: ଏକ୍ସପରେସନ୍ ସିଣ୍ଟାକ୍ସ କିମ୍ବା ଫିଲ୍ଡ ସୀମାବହିର୍ଭୂତ ତ୍ରୁଟି `InvalidExpr` ଏବଂ ଟାଇମ୍‌ଜୋନ୍ ଅଫସେଟ୍ ସୀମାବହିର୍ଭୂତ ତ୍ରୁଟି `InvalidTz`କୁ ଅନ୍ତର୍ଭୁକ୍ତ କରେ।

## ନିର୍ଭରତା

- [thiserror](https://crates.io/crates/thiserror)
