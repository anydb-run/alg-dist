# cron_tick

সম্পূর্ণ Rust-এ বাস্তবায়িত ৫-ফিল্ড ও ৬-ফিল্ডের গ্রেগোরিয়ান ক্যালেন্ডার cron এক্সপ্রেশন বিশ্লেষণ ও পরবর্তী ট্রিগার সময় গণনার লাইব্রেরি।

নির্ভুল গ্রেগোরিয়ান ক্যালেন্ডার গণনা ও বিট-মাস্ক অনুসন্ধানভিত্তিক বাস্তবায়ন; বাহ্যিক সময়-লাইব্রেরি বা ডেটাবেস উপাদানের ওপর নির্ভরশীল নয়। মানক ৫-ফিল্ড (মিনিট, ঘণ্টা, দিন, মাস, সপ্তাহ), ৬-ফিল্ড (সেকেন্ড, মিনিট, ঘণ্টা, দিন, মাস, সপ্তাহ), ম্যাক্রো বিকল্পনাম (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), তালিকা, পরিসর, ধাপ এবং ধনাত্মক-ঋণাত্মক টাইমজোন অফসেট সমর্থন করে।

## ব্যবহারের উদাহরণ

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // ৫-ফিল্ডের কার্যদিবসের সময়-নির্ধারণ এক্সপ্রেশন বিশ্লেষণ করুন (সোম থেকে শুক্রবার ০৯:৩০)।
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // ২০২৬-০১-০১ ০০:০০:০০ UTC (বৃহস্পতিবার)।
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // সেকেন্ড-ফিল্ডসহ ৬-ফিল্ডের এক্সপ্রেশন ও মানক ম্যাক্রো বিকল্পনাম বিশ্লেষণ করুন।
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // লিপ-বছরের ২৯ ফেব্রুয়ারির পরিকল্পনা: ২০২৪-০২-২৯ থেকে ৪ বছর লাফিয়ে ২০২৮-০২-২৯-এ যাওয়া।
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // অবৈধ এক্সপ্রেশন ও সীমা অতিক্রমকারী টাইমজোনের ক্ষেত্রে গঠিত ত্রুটি ফেরত দেয়।
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## ইন্টারফেস বিবরণ

- `CronExpr::parse`: ৫-ফিল্ড, ৬-ফিল্ড বা মানক ম্যাক্রো বিকল্পনামের cron এক্সপ্রেশন বিশ্লেষণ করে।
- `CronExpr::next_fire_sec`: ভিত্তি Unix সেকেন্ড-স্তরের টাইমস্ট্যাম্প ও টাইমজোন অফসেট (`[-43200, 50400]` সেকেন্ড) অনুযায়ী ভিত্তি সময়ের চেয়ে কঠোরভাবে বড় পরবর্তী ট্রিগার টাইমস্ট্যাম্প গণনা করে।
- `Error` ও `Result`: এক্সপ্রেশনের সিনট্যাক্স বা ফিল্ডের সীমা অতিক্রমের ত্রুটি `InvalidExpr` এবং টাইমজোন অফসেটের সীমা অতিক্রমের ত্রুটি `InvalidTz` অন্তর্ভুক্ত করে।

## নির্ভরতা

- [thiserror](https://crates.io/crates/thiserror)
