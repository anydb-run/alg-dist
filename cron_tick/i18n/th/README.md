# cron_tick

ไลบรารีวิเคราะห์นิพจน์ cron ปฏิทินเกรกอเรียนแบบ 5 ฟิลด์และ 6 ฟิลด์ รวมถึงคำนวณเวลาทำงานครั้งถัดไป พัฒนาด้วย Rust ล้วน。

ครอบคลุมการคำนวณปฏิทินเกรกอเรียนที่แม่นยำและการค้นหาด้วยบิตมาสก์ ไม่ต้องพึ่งพาไลบรารีเวลาหรือส่วนประกอบฐานข้อมูลภายนอก รองรับรูปแบบมาตรฐาน 5 ฟิลด์ (นาที, ชั่วโมง, วันของเดือน, เดือน, วันของสัปดาห์), 6 ฟิลด์ (วินาที, นาที, ชั่วโมง, วันของเดือน, เดือน, วันของสัปดาห์), ชื่อสมมติแบบมาโคร (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), รายการ, ช่วง, ขั้นตอน และการปรับออฟเซ็ตเขตเวลาทั้งบวกและลบ。

## ตัวอย่างการใช้งาน

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // วิเคราะห์นิพจน์เวลาทำงานแบบ 5 ฟิลด์ (วันจันทร์ถึงศุกร์ เวลา 09:30)。
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (วันพฤหัสบดี)。
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // วิเคราะห์นิพจน์แบบ 6 ฟิลด์ที่มีวินาทีพร้อมชื่อสมมติแบบมาโครมาตรฐาน。
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // วันที่ 29 กุมภาพันธ์ในปีอธิกสุรทิน วางแผนข้ามจาก 2024-02-29 ไปยัง 2028-02-29 โดยข้าม 4 ปี。
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // นิพจน์ที่ไม่ถูกต้องและเขตเวลาที่เกินขอบเขตจะคืนค่าข้อผิดพลาดแบบมีโครงสร้าง。
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## คำอธิบายอินเทอร์เฟซ

- `CronExpr::parse`: วิเคราะห์นิพจน์ cron แบบ 5 ฟิลด์, 6 ฟิลด์ หรือชื่อสมมติแบบมาโครมาตรฐาน。
- `CronExpr::next_fire_sec`: คำนวณค่าประทับเวลาของเวลาทำงานครั้งถัดไปซึ่งต้องมากกว่าเวลาอ้างอิง โดยใช้ค่าประทับเวลา Unix ระดับวินาทีและออฟเซ็ตเขตเวลา (ช่วง `[-43200, 50400]` วินาที)。
- `Error` และ `Result`: ครอบคลุมข้อผิดพลาดไวยากรณ์ของนิพจน์หรือฟิลด์ที่เกินขอบเขต `InvalidExpr` และข้อผิดพลาดออฟเซ็ตเขตเวลาที่เกินขอบเขต `InvalidTz`。

## ส่วนที่ต้องพึ่งพา

- [thiserror](https://crates.io/crates/thiserror)
