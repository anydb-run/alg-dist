# hlc_clock

Библиотека за монотона мешана логичка часовничка со проверка на горната граница на физичкото отстапување.

Во рамките на едно јадро обезбедува безбравно, строго монотоно генерирање временски жигови и капацитет за каузално спојување меѓу јазли. Кога системскиот стенд-часовник застане или се врати наназад, логичкиот брояч го одржува растечкиот парцијален поредок, а кога физичкото време на далечниот јазел го надмине еднапред зададениот праг на отстапување или логичкиот брояч се преполни, ажурирањето на локалната состојба се одбива.

## Пример за употреба

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Создава мешана логичка часовничка заснована на симулиран стенд-часовник.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Спојува далечни временски жигови што се во рамките на прагот на отстапување; логичкиот брояч се зголемува над далечниот жиг.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Одбива далечни временски жигови што го надминуваат максималниот праг на отстапување, при што локалната состојба останува непроменета.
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

  // Создава часовничка заснована на системскиот стенд-часовник и го напредува основниот HlcTs.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Опис на интерфејсите

- `HlcTs`: Мешан логички временски жиг составен од физички милисекунди и логички брояч, со поддршка за `tick` и `merge`.
- `WallClock`: Карактеристика на изворот на стенд-часовникот во милисекунди од Unix-епохата; вклучува системски стенд-часовник `SysWallClock` и тестовен `MockWallClock`.
- `HlcClock`: Еднојадрена мешана логичка часовничка со проверка на отстапувањето `max_drift_ms`, која ги нуди `system`, `new`, `now`, `observe`, `last` и `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: Подразбиената максимална вредност во милисекунди за дозволено физичко отстапување меѓу часовниците на јазлите.
- `HlcErr` и `HlcResult`: Типови на грешки што ги опфаќаат надминувањето на прагот на отстапување, преполнувањето на логичкиот брояч и неважечки прагови на отстапување.

## Зависности

- [thiserror](https://crates.io/crates/thiserror)
