# hlc_clock

ไลบรารีนาฬิกาตรรกะแบบผสมผสานที่เป็นโมโนโทนพร้อมการตรวจสอบขอบเขตบนของการเบี่ยงเบนเชิงกายภาพ

ให้ความสามารถในการสร้างแท็กเวลาแบบไร้ล็อกที่เป็นโมโนโทนอย่างเคร่งครัดและการรวมเหตุและผลข้ามโหนดภายในคอร์เดียว เมื่อนาฬิกาของระบบหยุดนิ่งหรือถูกย้อนกลับ จะอาศัยตัวนับตรรกะเพื่อรักษาการเพิ่มขึ้นแบบกึ่งอันดับ และจะปฏิเสธการอัปเดตสถานะภายในเครื่องเมื่อเวลาเชิงกายภาพจากระยะไกลเกินเกณฑ์การเบี่ยงเบนที่กำหนดไว้ล่วงหน้า หรือเมื่อตัวนับตรรกะล้น

## ตัวอย่างการใช้งาน

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // สร้างนาฬิกาตรรกะแบบผสมผสานโดยใช้นาฬิกาจำลอง
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // รวมแท็กเวลาจากระยะไกลที่อยู่ในเกณฑ์การเบี่ยงเบน และผลักตัวนับตรรกะให้แซงหน้าระยะไกล
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // ปฏิเสธแท็กเวลาจากระยะไกลที่เกินเกณฑ์การเบี่ยงเบนสูงสุด และสถานะภายในเครื่องยังคงไม่เปลี่ยนแปลง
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

  // สร้างนาฬิกาโดยใช้นาฬิกาของระบบ และเลื่อน HlcTs พื้นฐาน
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## คำอธิบายอินเทอร์เฟซ

- `HlcTs`: แท็กเวลาตรรกะแบบผสมผสานที่ประกอบด้วยมิลลิวินาทีเชิงกายภาพและตัวนับตรรกะ รองรับ `tick` และ `merge`
- `WallClock`: แทรตของแหล่งนาฬิกาในหน่วยมิลลิวินาทีนับจากยุค Unix มาพร้อมนาฬิกาของระบบ `SysWallClock` และ `MockWallClock` สำหรับการทดสอบ
- `HlcClock`: นาฬิกาตรรกะแบบผสมผสานภายในคอร์เดียวพร้อมการตรวจสอบการเบี่ยงเบน `max_drift_ms` มีให้ใช้ `system`, `new`, `now`, `observe`, `last` และ `max_drift_ms`
- `DEFAULT_MAX_DRIFT_MS`: จำนวนมิลลิวินาทีสูงสุดของการเบี่ยงเบนนาฬิกาเชิงกายภาพระหว่างโหนดที่อนุญาตโดยค่าเริ่มต้น
- `HlcErr` และ `HlcResult`: ครอบคลุมประเภทข้อผิดพลาด เช่น การเบี่ยงเบนเกินขีดจำกัด ตัวนับตรรกะล้น และเกณฑ์การเบี่ยงเบนที่ไม่ถูกต้อง

## ส่วนที่ต้องพึ่งพา

- [thiserror](https://crates.io/crates/thiserror)
