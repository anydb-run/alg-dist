# cron_tick

সম্পূৰ্ণ Rust-ত বাস্তৱায়িত ৫-ক্ষেত্ৰ আৰু ৬-ক্ষেত্ৰীয় গ্ৰেগৰীয় কেলেণ্ডাৰ cron এক্সপ্ৰেছন বিশ্লেষণ আৰু পৰৱৰ্তী ট্ৰিগাৰ সময় গণনা কৰা লাইব্ৰেৰী।

নিৰ্ভুল গ্ৰেগৰীয় কেলেণ্ডাৰ গণনা আৰু বিট-মাস্ক ৰিট্ৰিভেলৰ ওপৰত ভিত্তি কৰি বাস্তৱায়িত, বাহ্যিক সময় লাইব্ৰেৰী বা ডেটাবেছ উপাদানৰ ওপৰত নিৰ্ভৰশীল নহয়। মানক ৫-ক্ষেত্ৰ (মিনিট, ঘণ্টা, দিন, মাহ, সপ্তাহ), ৬-ক্ষেত্ৰ (ছেকেণ্ড, মিনিট, ঘণ্টা, দিন, মাহ, সপ্তাহ), মেক্ৰ' বিকল্পনাম (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), তালিকা, পৰিসৰ, পদক্ষেপ আৰু ধনাত্মক-ঋণাত্মক টাইমজ'ন অফছেট সমৰ্থন কৰে।

## ব্যৱহাৰৰ উদাহৰণ

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // ৫-ক্ষেত্ৰীয় কৰ্মদিনৰ সময়-নিৰ্ধাৰণ এক্সপ্ৰেছন বিশ্লেষণ কৰক (সোমবাৰৰ পৰা শুক্ৰবাৰ ০৯:৩০)।
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // ২০২৬-০১-০১ ০০:০০:০০ UTC (বৃহস্পতিবাৰ)।
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // ছেকেণ্ড ক্ষেত্ৰযুক্ত ৬-ক্ষেত্ৰীয় এক্সপ্ৰেছন আৰু মানক মেক্ৰ' বিকল্পনাম বিশ্লেষণ কৰক।
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // অধিবৰ্ষৰ ২৯ ফেব্ৰুৱাৰীৰ পৰিকল্পনা ২০২৪-০২-২৯ৰ পৰা ৪ বছৰ লাফ দি ২০২৮-০২-২৯লৈ যায়।
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // অবৈধ এক্সপ্ৰেছন আৰু সীমাৰ বাহিৰৰ টাইমজ'নে গঠিত ত্ৰুটি ঘূৰাই দিয়ে।
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## ইণ্টাৰফেচৰ বিৱৰণ

- `CronExpr::parse`: ৫-ক্ষেত্ৰীয়, ৬-ক্ষেত্ৰীয় বা মানক মেক্ৰ' বিকল্পনাম cron এক্সপ্ৰেছন বিশ্লেষণ কৰে।
- `CronExpr::next_fire_sec`: ভেঞ্চাৰ Unix ছেকেণ্ড-স্তৰৰ টাইমষ্টেম্প আৰু টাইমজ'ন অফছেট (`[-43200, 50400]` ছেকেণ্ড) অনুসৰি ভেঞ্চাৰ সময়তকৈ কঠোৰভাৱে অধিক পৰৱৰ্তী ট্ৰিগাৰ টাইমষ্টেম্প গণনা কৰে।
- `Error` আৰু `Result`: এক্সপ্ৰেছনৰ ছিন্টেক্স বা ক্ষেত্ৰৰ সীমা অতিক্ৰমৰ ত্ৰুটি `InvalidExpr` আৰু টাইমজ'ন অফছেটৰ সীমা অতিক্ৰমৰ ত্ৰুটি `InvalidTz` অন্তৰ্ভুক্ত কৰে।

## নিৰ্ভৰতা

- [thiserror](https://crates.io/crates/thiserror)
