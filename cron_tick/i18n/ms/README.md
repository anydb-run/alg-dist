# cron_tick

Pustaka penguraian ungkapan cron kalendar Gregory 5 medan dan 6 medan serta pengiraan masa pencetusan seterusnya, dilaksanakan sepenuhnya dalam Rust.

Diperkasa oleh aritmetik kalendar Gregory yang tepat dan carian topeng bit, tanpa bergantung pada pustaka masa luaran atau komponen pangkalan data. Menyokong 5 medan standard（minit, jam, hari, bulan, minggu）、6 medan（saat, minit, jam, hari, bulan, minggu）、alias makro（`@yearly`、`@annually`、`@monthly`、`@weekly`、`@daily`、`@midnight`、`@hourly`）、senarai, julat, langkah, serta ofset zon masa positif dan negatif.

## Contoh penggunaan

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Hurai ungkapan penjadualan hari bekerja 5 medan（09:30 dari Isnin hingga Jumaat）。
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC（Khamis）。
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Hurai ungkapan 6 medan yang mengandungi medan saat serta alias makro standard。
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Jadual pada 29 Februari tahun lompat melompat dari 2024-02-29 ke 2028-02-29 merentasi 4 tahun。
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Ungkapan tidak sah dan zon masa yang melebihi had mengembalikan ralat berstruktur。
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Penerangan antara muka

- `CronExpr::parse`：Menghurai ungkapan cron 5 medan, 6 medan atau alias makro standard。
- `CronExpr::next_fire_sec`：Mengira cap masa pencetusan seterusnya yang lebih besar secara tegas daripada masa rujukan berdasarkan cap masa aras saat Unix dan ofset zon masa（`[-43200, 50400]` saat）。
- `Error` dan `Result`：Merangkumi ralat sintaks ungkapan atau medan di luar julat `InvalidExpr` serta ralat ofset zon masa di luar julat `InvalidTz`。

## Kebergantungan

- [thiserror](https://crates.io/crates/thiserror)
