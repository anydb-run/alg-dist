# cron_tick

纯 Rust 实现的 5 字段与 6 字段格里高利历 cron 表达式解析与下次触发时间计算库。

基于精确的格里高利历日历算术与位掩码检索实现，不依赖外部时间库与数据库组件。支持标准 5 字段（分、时、日、月、周）、6 字段（秒、分、时、日、月、周）、宏别名（`@yearly`、`@annually`、`@monthly`、`@weekly`、`@daily`、`@midnight`、`@hourly`）、列表、范围、步长及正负时区偏移。

## 使用示例

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // 解析 5 字段工作日定时表达式（周一至周五 09:30）。
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC（周四）。
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // 解析带秒字段的 6 字段表达式与标准宏别名。
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // 闰年 2 月 29 日计划从 2024-02-29 跨 4 年跳转至 2028-02-29。
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // 非法表达式与越界时区返回结构化错误。
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## 接口说明

- `CronExpr::parse`：解析 5 字段、6 字段或标准宏别名 cron 表达式。
- `CronExpr::next_fire_sec`：根据基准 Unix 秒级时间戳与时区偏移（`[-43200, 50400]` 秒）计算严格大于基准时间的下一次触发时间戳。
- `Error` 与 `Result`：涵盖表达式语法或字段越界错误 `InvalidExpr` 与时区偏移越界错误 `InvalidTz`。

## 依赖

- [thiserror](https://crates.io/crates/thiserror)
