# cron_tick

Pustaka untuk analisis ekspresi cron 5 field dan 6 field kalender Gregorian serta perhitungan waktu pemicuan berikutnya, diimplementasikan dalam Rust murni.

Diimplementasikan berdasarkan aritmetika kalender Gregorian yang presisi dan penelusuran bitmask, tanpa bergantung pada pustaka waktu eksternal maupun komponen basis data. Mendukung 5 field standar (menit, jam, tanggal, bulan, hari), 6 field (detik, menit, jam, tanggal, bulan, hari), alias makro (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), daftar, rentang, langkah, serta offset zona waktu positif dan negatif.

## Contoh Penggunaan

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Analisis ekspresi jadwal 5 field untuk hari kerja (Senin–Jumat pukul 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (Kamis).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Analisis ekspresi 6 field dengan field detik beserta alias makro standar.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Jadwal 29 Februari di tahun kabisat melompat dari 2024-02-29 melewati 4 tahun ke 2028-02-29.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Ekspresi tidak valid dan zona waktu di luar rentang mengembalikan error terstruktur.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Dokumentasi Antarmuka

- `CronExpr::parse`: Menganalisis ekspresi cron 5 field, 6 field, atau alias makro standar.
- `CronExpr::next_fire_sec`: Menghitung timestamp pemicuan berikutnya yang secara ketat lebih besar dari waktu acuan, berdasarkan timestamp Unix detik dan offset zona waktu (`[-43200, 50400]` detik).
- `Error` dan `Result`: Mencakup error sintaks ekspresi atau field di luar rentang `InvalidExpr` serta error offset zona waktu di luar rentang `InvalidTz`.

## Ketergantungan

- [thiserror](https://crates.io/crates/thiserror)
