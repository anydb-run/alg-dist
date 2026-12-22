# hlc_clock

Thư viện đồng hồ logic hỗn hợp đơn điệu có kiểm tra giới hạn trên của độ trôi vật lý.

Cung cấp khả năng sinh dấu thời gian không khóa, đơn điệu nghiêm ngặt và hợp nhất nhân quả giữa các nút trong một lõi. Khi đồng hồ tường hệ thống bị dừng hoặc quay ngược, dựa vào bộ đếm logic để duy trì thứ tự từng phần tăng dần, đồng thời từ chối cập nhật trạng thái cục bộ khi thời gian vật lý từ xa vượt quá ngưỡng trôi đặt trước hoặc bộ đếm logic bị tràn.

## Ví dụ sử dụng

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Tạo đồng hồ logic hỗn hợp dựa trên đồng hồ tường mô phỏng.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Hợp nhất dấu thời gian từ xa trong ngưỡng trôi, bộ đếm logic tiến vượt qua giá trị từ xa.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Từ chối dấu thời gian từ xa vượt quá ngưỡng trôi tối đa, và trạng thái cục bộ được giữ nguyên.
  let too_far = HlcTs::new(2_000, 0);
  if let Err(HlcErr::ClockDriftExceeded {
    remote_ms,
    local_ms,
    max_drift_ms,
  }) = clock.observe(too_far)
  {
    println!(
      "drift rejected: remote={remote_ms}ms local={local_ms}ms limit={max_drift_ms}ms last={:?}",
      clock.last()
    );
  }

  // Tạo đồng hồ dựa trên đồng hồ tường hệ thống và đẩy tiến HlcTs bên dưới.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Mô tả giao diện

- `HlcTs`: Dấu thời gian logic hỗn hợp được cấu thành từ mili giây vật lý và bộ đếm logic, hỗ trợ `tick` và `merge`.
- `WallClock`: Đặc trưng nguồn đồng hồ tường mili giây tính từ kỷ nguyên Unix, tích hợp sẵn đồng hồ tường hệ thống `SysWallClock` và `MockWallClock` dùng cho kiểm thử.
- `HlcClock`: Đồng hồ logic hỗn hợp đơn lõi có kiểm tra độ trôi `max_drift_ms`, cung cấp `system`, `new`, `now`, `observe`, `last` và `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: Số mili giây trôi đồng hồ vật lý tối đa giữa các nút được phép theo mặc định.
- `HlcErr` và `HlcResult`: Các kiểu lỗi bao gồm trôi vượt giới hạn, bộ đếm logic tràn và ngưỡng trôi không hợp lệ, v.v.

## Phụ thuộc

- [thiserror](https://crates.io/crates/thiserror)
