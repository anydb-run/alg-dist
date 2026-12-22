# cron_tick

పూర్తిగా Rustలో అమలు చేసిన 5-ఫీల్డ్ మరియు 6-ఫీల్డ్ గ్రెగోరియన్ క్యాలెండర్ cron ఎక్స్‌ప్రెషన్‌లను పార్స్ చేసి, తదుపరి ట్రిగ్గర్ సమయాన్ని గణించే లైబ్రరీ.

కచ్చితమైన గ్రెగోరియన్ క్యాలెండర్ అరిథ్మెటిక్ మరియు బిట్‌మాస్క్ రీట్రీవల్‌పై ఆధారపడి అమలు చేయబడింది; బాహ్య సమయ లైబ్రరీలు లేదా డేటాబేస్ కాంపోనెంట్‌లను ఆధారపడదు. ప్రామాణిక 5-ఫీల్డ్‌లు (నిమిషం, గంట, రోజు, నెల, వారం), 6-ఫీల్డ్‌లు (సెకన్, నిమిషం, గంట, రోజు, నెల, వారం), మ్యాక్రో అలియాస్‌లు (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), జాబితాలు, పరిధులు, స్టెప్ విలువలు మరియు ధనాత్మక/ఋణాత్మక టైమ్‌జోన్ ఆఫ్‌సెట్‌లను మద్దతు ఇస్తుంది.

## ఉపయోగ ఉదాహరణ

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // 5-ఫీల్డ్ వారపు రోజు షెడ్యూల్ ఎక్స్‌ప్రెషన్‌ను పార్స్ చేయండి (సోమవారం నుంచి శుక్రవారం వరకు 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (గురువారం).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // సెకన్ ఫీల్డ్‌తో కూడిన 6-ఫీల్డ్ ఎక్స్‌ప్రెషన్‌ను మరియు ప్రామాణిక మ్యాక్రో అలియాస్‌లను పార్స్ చేయండి.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // లీప్ సంవత్సరంలోని ఫిబ్రవరి 29న, 2024-02-29 నుంచి 4 సంవత్సరాలు దూరం 2028-02-29కు జంప్ చేయాల్సిన ప్రణాళిక.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // అక్రమ ఎక్స్‌ప్రెషన్‌లు మరియు పరిధి దాటే టైమ్‌జోన్‌లు స్ట్రక్చర్డ్ తప్పులను తిరిగి ఇస్తాయి.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## ఇంటర్‌ఫేస్ వివరణ

- `CronExpr::parse`: 5-ఫీల్డ్, 6-ఫీల్డ్ లేదా ప్రామాణిక మ్యాక్రో అలియాస్ cron ఎక్స్‌ప్రెషన్‌లను పార్స్ చేస్తుంది.
- `CronExpr::next_fire_sec`: బేస్ Unix సెకన్-స్థాయి టైమ్‌స్టాంప్ మరియు టైమ్‌జోన్ ఆఫ్‌సెట్ (`[-43200, 50400]` సెకన్లు) ఆధారంగా, బేస్ సమయానికి కచ్చితంగా తరువాతి తదుపరి ట్రిగ్గర్ టైమ్‌స్టాంప్‌ను గణిస్తుంది.
- `Error` మరియు `Result`: ఎక్స్‌ప్రెషన్ సింటాక్స్ లేదా ఫీల్డ్ పరిధి దాటినప్పుడు `InvalidExpr` తప్పును, టైమ్‌జోన్ ఆఫ్‌సెట్ పరిధి దాటినప్పుడు `InvalidTz` తప్పును కవర్ చేస్తాయి.

## ఆధారాలు

- [thiserror](https://crates.io/crates/thiserror)
