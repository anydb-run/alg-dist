# hlc_clock

Библиотека монотоне мешовите логичке сатнице са провером горње границе физичког одступања.

Унутар једног језгра обезбеђује генерисање временских ознака без закључавања, строго монотоно, као и капацитет за каузално спајање између чворова. Када се системски зидни сат заустави или врати уназад, ослања се на логички бројач да одржи растући делимични поредак, а када удаљено физичко време пређе унапред подешени праг одступања или логички бројач прелије, одбија ажурирање локалног стања.

## Пример употребе

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Креира мешовиту логичку сатницу засновану на симулираном зидном сату.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Спаја удаљене временске ознаке које су унутар прага одступања и помера логички бројач изнад удаљеног времена.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Одбија удаљене временске ознаке које превазилазе максимални праг одступања, док локално стање остаје непромењено.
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

  // Креира сатницу засновану на системском зидном сату и помера основни HlcTs.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Опис интерфејса

- `HlcTs`: мешовита логичка временска ознака састављена од физичких милисекунди и логичког бројача, која подржава `tick` и `merge`.
- `WallClock`: карактеристика извора зидног сата у милисекундама од Уникс ере; укључује системски зидни сат `SysWallClock` и пробни `MockWallClock`.
- `HlcClock`: једнојезгарна мешовита логичка сатница са провером одступања `max_drift_ms`, која пружа `system`, `new`, `now`, `observe`, `last` и `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: подразумевани максимални број милисекунди физичког одступања између чворова који је дозвољен.
- `HlcErr` и `HlcResult`: покривају типове грешака као што су прекорачење прага одступања, преливање логичког бројача и неважећи праг одступања.

## Зависности

- [thiserror](https://crates.io/crates/thiserror)
