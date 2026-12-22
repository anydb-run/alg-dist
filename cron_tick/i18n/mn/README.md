# cron_tick

100% Rust-аар хэрэгжүүлсэн, 5 болон 6 талт Григорийн тооллын cron илэрхийллийг задлан шинжилж дараагийн үйлдэл эхлэх хугацааг тооцоолох сан.

Нарийвчлагдсан Григорийн календарийн арифметик болон битийн маскийн хайлтын аргаар хэрэгжүүлсэн, гадаад цаг хугацааны сан болон өгөгдлийн сангийн бүрэлдэхүүн хэсэгтэй хамааралгүй. Стандарт 5 талт (минут, цаг, өдөр, сар, долоо хоног), 6 талт (секунд, минут, цаг, өдөр, сар, долоо хоног), макрон нэршил (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), жагсаалт, муж, алхмын утга, эерэг болон сөрөг цагийн бүсийн шилжилтийг дэмждэг.

## Хэрэглээний жишээ

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // 5 талт ажлын өдрийн хугацааны илэрхийллийг задлана (Даваагаас Баасан гараг 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (Пүрэв гараг).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Секундийн талттай 6 талт илэрхийлэл болон стандарт макрон нэршлийг задлана.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Үлгэр жилд 2-р сарын 29-ний төлөвлөгөө 2024-02-29-ээс 4 жилийн завсраар 2028-02-29 руу шилжинэ.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Хууль бус илэрхийлэл болон хязгаарын гаднах цагийн бүс нь бүтэцтэй алдааг буцаана.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Интерфейсийн тайлбар

- `CronExpr::parse`: 5 талт, 6 талт эсвэл стандарт макрон нэршилтэй cron илэрхийллийг задлана.
- `CronExpr::next_fire_sec`: Суурь Unix секундын тамга болон цагийн бүсийн шилжилт (`[-43200, 50400]` секунд)-д үндэслэн суурь цагаас хатуу их дараагийн үйлдэл эхлэх тамгыг тооцоолно.
- `Error` болон `Result`: Илэрхийллийн синтакс эсвэл талтын хязгаарын алдаа `InvalidExpr`, цагийн бүсийн шилжилтийн хязгаарын алдаа `InvalidTz` зэргийг хамарна.

## Хамаарал

- [thiserror](https://crates.io/crates/thiserror)
