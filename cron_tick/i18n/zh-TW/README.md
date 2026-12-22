# cron_tick

以純 Rust 實現的 5 欄位與 6 欄位格里高利曆 cron 表達式解析與下次觸發時間計算庫。

基於精確的格里高利曆日曆算術與位元遮罩檢索實現，不依賴外部時間庫與資料庫元件。支援標準 5 欄位（分、時、日、月、週）、6 欄位（秒、分、時、日、月、週）、宏別名（`@yearly`、`@annually`、`@monthly`、`@weekly`、`@daily`、`@midnight`、`@hourly`）、清單、範圍、步長及正負時區偏移。

## 使用範例

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // 解析 5 欄位工作日定時表達式（週一至週五 09:30）。
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC（週四）。
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // 解析含秒欄位的 6 欄位表達式與標準宏別名。
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // 閏年 2 月 29 日計畫從 2024-02-29 跨 4 年跳轉至 2028-02-29。
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // 無效表達式與越界時區傳回結構化錯誤。
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## 介面說明

- `CronExpr::parse`：解析 5 欄位、6 欄位或標準宏別名 cron 表達式。
- `CronExpr::next_fire_sec`：根據基準 Unix 秒級時間戳與時區偏移（`[-43200, 50400]` 秒）計算嚴格大於基準時間的下一次觸發時間戳。
- `Error` 與 `Result`：涵蓋表達式語法或欄位越界錯誤 `InvalidExpr` 與時區偏移越界錯誤 `InvalidTz`。

## 依賴

- [thiserror](https://crates.io/crates/thiserror)
