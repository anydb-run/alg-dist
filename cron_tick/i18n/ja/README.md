# cron_tick

純粋なRustで実装された、5フィールドおよび6フィールドのグレゴリオ暦Cron式解析と次回トリガー時間計算ライブラリ。

正確なグレゴリオ暦の暦計算とビットマスク検索に基づき実装されており、外部の時間関連ライブラリやデータベースコンポーネントに依存しません。標準的な5フィールド（分、時、日、月、週）、6フィールド（秒、分、時、日、月、週）、マクロエイリアス（`@yearly`、`@annually`、`@monthly`、`@weekly`、`@daily`、`@midnight`、`@hourly`）、リスト、範囲、ステップ、正負のタイムゾーンオフセットに対応しています。

## 使用例

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // 5フィールドの平日定期実行式（月曜～金曜の09:30）を解析。
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC（木曜日）。
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // 秒フィールドを含む6フィールド式と標準マクロエイリアスを解析。
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // 閏年の2月29日のタスクを、2024-02-29から4年飛ばして2028-02-29へジャンプ。
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // 不正な式や範囲外のタイムゾーンは、構造化されたエラーを返します。
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## インターフェース説明

- `CronExpr::parse`：5フィールド、6フィールド、または標準マクロエイリアスのCron式を解析します。
- `CronExpr::next_fire_sec`：基準となるUnix秒単位のタイムスタンプとタイムゾーンオフセット（`[-43200, 50400]`秒）に基づき、基準時刻より厳密に大きい次回のトリガータイムスタンプを計算します。
- `Error`と`Result`：式の構文エラーやフィールドの範囲外を示す`InvalidExpr`、タイムゾーンオフセットの範囲外を示す`InvalidTz`をカバーします。

## 依存関係

- [thiserror](https://crates.io/crates/thiserror)
