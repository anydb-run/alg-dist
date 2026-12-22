# cron_tick

ຫ້ອງປະກອບສຳລັບວິເຄາະນິພົດ cron ປະຕິທິນ Gregorian ແບບ 5 ຟີລດ ແລະ 6 ຟີລດ ພ້ອມຄຳນວນເວລາເປີດເຊິ່ງຄັ້ງຕໍ່ໄປ ທີ່ພັດທະນາດ້ວຍ Rust ລ້ວນ.

ພັດທະນາໂດຍອີງໃສ່ການຄຳນວນປະຕິທິນ Gregorian ທີ່ຖືກຕ້ອງ ແລະ ການຄົ້ນຫາແບບໄບຕ໌ມາສກ໌, ບໍ່ອີງໃສ່ຫ້ອງສະໝຸດເວລາ ແລະ ສ່ວນປະກອບຖານຂໍ້ມູນພາຍນອກ. ຮອງຮັບ 5 ຟີລດມາດຕະຖານ (ນາທີ, ຊົ່ວໂມງ, ມື້, ເດືອນ, ອາທິດ), 6 ຟີລດ (ວິນາທີ, ນາທີ, ຊົ່ວໂມງ, ມື້, ເດືອນ, ອາທິດ), ຊື່ຫຍໍ້ແບບໂຮ (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), ລາຍການ, ໄລຍະ, ຂັ້ນຕອນ ແລະ ການເລື່ອນເຂດເວລາທັງບວກ ແລະ ລົບ.

## ຕົວຢ່າງການນຳໃຊ້

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // ວິເຄາະນິພົດກຳນົດເວລາໃນມື້ເຮັດວຽກແບບ 5 ຟີລດ (ວັນຈັນຫາ ວັນສຸກ 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (ວັນພະຫັດ).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // ວິເຄາະນິພົດແບບ 6 ຟີລດທີ່ມີຟີລດວິນາທີ ແລະ ຊື່ຫຍໍ້ແບບໂຮມາດຕະຖານ.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // ການວາງແຜນວັນທີ 29 ກຸມພາໃນປີອະທິກະສຸລະທິ ຈະຂ້າມຈາກ 2024-02-29 ໄປ 4 ປີ ເປັນ 2028-02-29.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // ນິພົດທີ່ບໍ່ຖືກຕ້ອງ ແລະ ເຂດເວລາທີ່ເກີນຂອບເຂດ ຈະສົ່ງຄືນຂໍ້ຜິດພາດແບບມີໂຄງສ້າງ.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## ຄຳອະທິບາຍອິນເຕີເຟດ

- `CronExpr::parse`：ວິເຄາະນິພົດ cron ແບບ 5 ຟີລດ, 6 ຟີລດ ຫຼື ຊື່ຫຍໍ້ແບບໂຮມາດຕະຖານ.
- `CronExpr::next_fire_sec`：ອີງໃສ່ແທັມບ໌ເວລາ Unix ລະດັບວິນາທີ ແລະ ການເລື່ອນເຂດເວລາ (`[-43200, 50400]` ວິນາທີ) ເພື່ອຄຳນວນແທັມບ໌ເວລາເປີດເຊິ່ງຄັ້ງຕໍ່ໄປທີ່ຫຼາຍກວ່າເວລາອ້າງອີງຢ່າງເຂັ້ມງວດ.
- `Error` ແລະ `Result`：ກວມເອົາຂໍ້ຜິດພາດດ້ານໄວຍາກອນຂອງນິພົດ ຫຼື ຟີລດເກີນຂອບເຂດ `InvalidExpr` ແລະ ຂໍ້ຜິດພາດການເລື່ອນເຂດເວລາເກີນຂອບເຂດ `InvalidTz`.

## ການຂຶ້ນກັບ

- [thiserror](https://crates.io/crates/thiserror)
