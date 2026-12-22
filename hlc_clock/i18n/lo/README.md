# hlc_clock

ຫໍສະໝຸດນາຍົກເວລາໂລຈິກແບບປະສົມທີ່ເພີ່ມຂຶ້ນຢ່າງຕໍ່ເນື່ອງ ພ້ອມການກວດສອບຂອບເຂດເທິງຂອງການເລື່ອນເວລາທາງກາຍະພາບ.

ໃນຄອບຄົວດຽວ ສະໜອງຄວາມສາມາດສ້າງແທັມບໄລທີ່ບໍ່ໃຊ້ລັອກ ແລະ ເພີ່ມຂຶ້ນຢ່າງເຂັ້ມງວດ ພ້ອມທັງລວມເຫດຜົນຂ້າມໂນດໄດ້. ເມື່ອນາຍົກເວລາຂອງລະບົບຢຸດຊະງັກ ຫຼື ຍ້ອນກັບຫຼັງ ມັນຈະອາໄສຕົວນັບເຊີງໂລຈິກເພື່ອຮັກສາການເພີ່ມຂຶ້ນແບບລຳດັບບໍ່ສົມບູນ ແລະ ຈະປະຕິເສດການອັບເດດສະຖານະພາຍໃນ ເມື່ອເວລາທາງກາຍະພາບຈາກໂນດໄກຜ່ານເກນການເລື່ອນທີ່ກຳນົດໄວ້ ຫຼື ເມື່ອຕົວນັບເຊີງໂລຈິກເຕັມ.

## ຕົວຢ່າງການນຳໃຊ້

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // ສ້າງນາຍົກເວລາໂລຈິກແບບປະສົມໂດຍອີງໃສ່ນາຍົກເວລາທາງກາຍະພາບຈຳລອງ.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // ລວມເອົາແທັມບໄລຈາກໂນດໄກທີ່ຢູ່ໃນເກນການເລື່ອນ ແລະ ໃຫ້ຕົວນັບເຊີງໂລຈິກເລື່ອນໄປຂ້າງໜ້າເກີນກວ່າຝ່າຍໄກ.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // ປະຕິເສດແທັມບໄລຈາກໂນດໄກທີ່ຜ່ານເກນການເລື່ອນສູງສຸດ ແລະ ຮັກສາສະຖານະພາຍໃນໄວ້ຄືເກົ່າ.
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

  // ສ້າງນາຍົກເວລາໂດຍອີງໃສ່ນາຍົກເວລາທາງກາຍະພາບຂອງລະບົບ ແລະ ເລື່ອນ HlcTs ພື້ນຖານໄປຂ້າງໜ້າ.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## ຄຳອະທິບາຍອິນເຕີເຟສ

- `HlcTs`: ແທັມບໄລໂລຈິກແບບປະສົມທີ່ປະກອບດ້ວຍມິນລິວິນາທີທາງກາຍະພາບ ແລະ ຕົວນັບເຊີງໂລຈິກ ຮອງຮັບ `tick` ແລະ `merge`.
- `WallClock`: ລັກສະນະແຫຼ່ງທີ່ມາຂອງນາຍົກເວລາທາງກາຍະພາບນັບເປັນມິນລິວິນາທີຕາມຍຸກ Unix ທີ່ມີໃນຕົວ ຄື ນາຍົກເວລາທາງກາຍະພາບຂອງລະບົບ `SysWallClock` ແລະ `MockWallClock` ສຳລັບການທົດສອບ.
- `HlcClock`: ນາຍົກເວລາໂລຈິກແບບປະສົມໃນຄອບຄົວດຽວທີ່ມີການກວດສອບການເລື່ອນ `max_drift_ms` ໃຫ້ບໍລິການ `system`, `new`, `now`, `observe`, `last` ແລະ `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: ຈຳນວນມິນລິວິນາທີສູງສຸດທີ່ອະນຸຍາດໃຫ້ເກີດການເລື່ອນຂອງນາຍົກເວລາທາງກາຍະພາບລະຫວ່າງໂນດເປັນຄ່າເລີ່ມຕົ້ນ.
- `HlcErr` ແລະ `HlcResult`: ກວມເອົາປະເພດຂໍ້ຜິດພາດ ເຊັ່ນ ການເລື່ອນເກີນເກນ, ຕົວນັບເຊີງໂລຈິກເຕັມ ແລະ ເກນການເລື່ອນທີ່ບໍ່ຖືກຕ້ອງ.

## ການຂຶ້ນກັບ

- [thiserror](https://crates.io/crates/thiserror)
