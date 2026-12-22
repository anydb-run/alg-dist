# cron_tick

Thư viện phân tích biểu thức cron lịch Gregory 5 trường và 6 trường, đồng thời tính toán thời gian kích hoạt tiếp theo, được triển khai hoàn toàn bằng Rust.

Được triển khai dựa trên phép số học lịch Gregory chính xác và truy xuất bằng mặt nạ bit, không phụ thuộc vào thư viện thời gian hay thành phần cơ sở dữ liệu bên ngoài. Hỗ trợ 5 trường tiêu chuẩn (phút, giờ, ngày, tháng, tuần), 6 trường (giây, phút, giờ, ngày, tháng, tuần), bí danh macro (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), danh sách, phạm vi, bước nhảy và độ lệch múi giờ dương và âm.

## Ví dụ sử dụng

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Phân tích biểu thức định kỳ 5 trường cho ngày làm việc (từ thứ Hai đến thứ Sáu, 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (thứ Năm).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Phân tích biểu thức 6 trường có trường giây và các bí danh macro tiêu chuẩn.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Lịch cho ngày 29 tháng 2 năm nhuận, nhảy từ 2024-02-29 qua 4 năm đến 2028-02-29.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Biểu thức không hợp lệ và độ lệch múi giờ vượt giới hạn sẽ trả về lỗi có cấu trúc.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Mô tả giao diện

- `CronExpr::parse`: Phân tích biểu thức cron 5 trường, 6 trường hoặc bí danh macro tiêu chuẩn.
- `CronExpr::next_fire_sec`: Dựa trên dấu thời gian Unix tính bằng giây làm cơ sở và độ lệch múi giờ (trong khoảng `[-43200, 50400]` giây), tính toán dấu thời gian kích hoạt tiếp theo lớn hơn nghiêm ngặt so với thời gian cơ sở.
- `Error` và `Result`: Bao gồm lỗi cú pháp biểu thức hoặc trường vượt giới hạn `InvalidExpr` và lỗi độ lệch múi giờ vượt giới hạn `InvalidTz`.

## Phụ thuộc

- [thiserror](https://crates.io/crates/thiserror)
