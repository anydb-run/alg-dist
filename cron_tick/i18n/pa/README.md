# cron_tick

ਸ਼ੁੱਧ Rust ਵਿੱਚ ਲਾਗੂ ਕੀਤੀ 5-ਫੀਲਡ ਅਤੇ 6-ਫੀਲਡ ਗ੍ਰੇਗੋਰੀਅਨ ਕੈਲੰਡਰ cron ਐਕਸਪ੍ਰੈਸ਼ਨ ਪਾਰਸਿੰਗ ਅਤੇ ਅਗਲੇ ਟ੍ਰਿਗਰ ਸਮੇਂ ਦੀ ਗਣਨਾ ਲਾਇਬ੍ਰੇਰੀ।

ਸਹੀ ਗ੍ਰੇਗੋਰੀਅਨ ਕੈਲੰਡਰ ਅੰਕਗਣਿਤ ਅਤੇ ਬਿਟਮਾਸਕ ਖੋਜ 'ਤੇ ਅਧਾਰਿਤ ਲਾਗੂ ਕੀਤਾ ਗਿਆ, ਬਾਹਰੀ ਸਮਾਂ ਲਾਇਬ੍ਰੇਰੀ ਅਤੇ ਡਾਟਾਬੇਸ ਕੰਪੋਨੈਂਟਾਂ 'ਤੇ ਨਿਰਭਰ ਨਹੀਂ ਕਰਦਾ। ਸਟੈਂਡਰਡ 5-ਫੀਲਡ (ਮਿੰਟ, ਘੰਟਾ, ਦਿਨ, ਮਹੀਨਾ, ਹਫ਼ਤੇ ਦਾ ਦਿਨ), 6-ਫੀਲਡ (ਸਕਿੰਟ, ਮਿੰਟ, ਘੰਟਾ, ਦਿਨ, ਮਹੀਨਾ, ਹਫ਼ਤੇ ਦਾ ਦਿਨ), ਮੈਕਰੋ ਉਪਨਾਮ (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), ਸੂਚੀ, ਰੇਂਜ, ਸਟੈਪ ਅਤੇ ਧਨ/ਰਿਣਾਤਮਕ ਟਾਈਮਜ਼ੋਨ ਆਫਸੈੱਟ ਦਾ ਸਮਰਥਨ ਕਰਦਾ ਹੈ।

## ਵਰਤੋਂ ਦੀ ਉਦਾਹਰਨ

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // 5-ਫੀਲਡ ਵਾਲੇ ਕੰਮਕਾਜੀ ਦਿਨਾਂ ਦੇ ਟਾਈਮਿੰਗ ਐਕਸਪ੍ਰੈਸ਼ਨ ਨੂੰ ਪਾਰਸ ਕਰੋ（ਸੋਮਵਾਰ ਤੋਂ ਸ਼ੁੱਕਰਵਾਰ 09:30）।
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC（ਵੀਰਵਾਰ）。
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // ਸਕਿੰਟ ਫੀਲਡ ਵਾਲੇ 6-ਫੀਲਡ ਐਕਸਪ੍ਰੈਸ਼ਨ ਅਤੇ ਸਟੈਂਡਰਡ ਮੈਕਰੋ ਉਪਨਾਮਾਂ ਨੂੰ ਪਾਰਸ ਕਰੋ।
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // ਲਿਪਜਾਤਰੀ ਸਾਲ ਦਾ 29 ਫਰਵਰੀ ਯੋਜਨਾ 2024-02-29 ਤੋਂ 4 ਸਾਲ ਪਾਰ ਕਰਕੇ 2028-02-29 ਤੱਕ ਛੱਲਦਾ ਹੈ।
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // ਗਲਤ ਇਖਤਿਆਬ ਅਤੇ ਸੀਮਾ ਬਾਹਰ ਟਾਈਮਜ਼ੋਨ ਲਈ ਸੰਰਚਨਾਤਮਕ ਗਲਤੀ ਮੁੜਦੀ ਹੈ।
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## ਇੰਟਰਫੇਸ ਵੇਰਵਾ

- `CronExpr::parse`：5 ਖੇਤਰ, 6 ਖੇਤਰ ਜਾਂ ਮਿਆਰੀ ਮੈਕਰੋ ਐਲੀਅਸ ਕ੍ਰੋਨ ਇਖਤਿਆਬ ਪਾਰਸ ਕਰਦਾ ਹੈ।
- `CronExpr::next_fire_sec`：ਮੂਲ Unix ਸਕਿੰਟ-ਪੱਧਰੀ ਟਾਈਮਸਟੈਮ ਅਤੇ ਟਾਈਮਜ਼ੋਨ ਵਿਲਖੀਅਤੀ（`[-43200, 50400]` ਸਕਿੰਟ）ਦੇ ਅਧਾਰ 'ਤੇ ਮੂਲ ਸਮੇਂ ਤੋਂ ਕਟਿਵ ਤੌਰ 'ਤੇ ਵੱਧ ਅਗਲਾ ਟ੍ਰਿਗਰ ਟਾਈਮਸਟੈਮ ਗਿਣਦਾ ਹੈ।
- `Error` ਤੇ `Result`：ਇਖਤਿਆਬ ਸੁਤਰਾੰਗ ਜਾਂ ਖੇਤਰ ਸੀਮਾ ਬਾਹਰ ਗਲਤੀ `InvalidExpr` ਅਤੇ ਟਾਈਮਜ਼ੋਨ ਵਿਲਖੀਅਤੀ ਸੀਮਾ ਬਾਹਰ ਗਲਤੀ `InvalidTz` ਸ਼ਾਮਿਲ ਹਨ।

## ਨਿਰਭਰਤਾਵਾਂ

- [thiserror](https://crates.io/crates/thiserror)
