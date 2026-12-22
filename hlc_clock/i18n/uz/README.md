# hlc_clock

Fizik siljish yuqori chegarasini tekshiradigan monoton aralash mantiqiy soat kutubxonasi.

Bitta yadro ichida kilitsiz, qat'iy monoton zamon belgilari yaratish va tugunlararo sababiy birlashtirish imkonini beradi. Tizim devor soati to'xtab qolsa yoki orqaga siljitsa, mantiqiy hisoblagich yordamida qisman tartibning o'sishini saqlaydi; uzoqdagi fizik vaqt oldindan belgilangan siljish chegarasidan oshsa yoki mantiqiy hisoblagich toshib ketsa, mahalliy holatning yangilanishini rad etadi.

## Ishlatish misoli

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Simulyatsiya qilingan devor soatiga asoslangan aralash mantiqiy soatni yaratish.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Siljish chegarasi doirasidagi uzoqdagi zamon belgilarini birlashtirish, mantiqiy hisoblagichni uzoqdagi qiymatdan yuqoriga olib chiqish.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Maksimal siljish chegarasidan oshgan uzoqdagi zamon belgilarini rad etish, mahalliy holatni o'zgartirmaslik.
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

  // Tizim devor soatiga asoslangan soatni yaratish va uning ichki HlcTs belgisini ilgari surish.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Interfeys tavsifi

- `HlcTs`: fizik millisoniya va mantiqiy hisoblagichdan tashkil topgan aralash mantiqiy zamon belgisi; `tick` va `merge` metodlarini qo'llab-quvvatlaydi.
- `WallClock`: Unix davri boshlangan paytdan hisoblangan millisoniyali devor soati manbasi; tizim devor soati `SysWallClock` va sinov uchun `MockWallClock`ni o'z ichiga oladi.
- `HlcClock`: `max_drift_ms` siljish tekshiruvi bilan jihozlangan bitta yadroli aralash mantiqiy soat; `system`, `new`, `now`, `observe`, `last` va `max_drift_ms` funksiyalarini taqdim etadi.
- `DEFAULT_MAX_DRIFT_MS`: tugunlar o'rtasidagi fizik soat siljishining ruxsat etiladigan maksimal qiymati millisoniyada.
- `HlcErr` va `HlcResult`: siljish chegarasidan oshish, mantiqiy hisoblagichning toshib ketishi, nojo'ya siljish chegarasi kabi xatolik turlarini qamrab oladi.

## Bog'liqliklar

- [thiserror](https://crates.io/crates/thiserror)
