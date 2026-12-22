# hlc_clock

Библиотека за монотонен смесен логически часовник с проверка на горна граница на физическото отместване.

В рамките на едно ядро осигурява генериране на строго монотонни времеви печати и причинно обединяване между възли без блокиране. При застой или обратно въртане на системния стенен часовник логическият брояч поддържа нарастващ частичен ред, а когато физическото време на отдалечения възел надхвърли зададения праг на отместване или логическият брояч прелиее, обновяването на локалното състояние се отказва.

## Пример за употреба

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Създаване на смесен логически часовник, базиран на симулиран стенен часовник.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Обединяване на отдалечени времеви печати в рамките на прага на отместване и надхвърляне на отдалечения чрез логическия брояч.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Отказване на отдалечени времеви печати, надхвърлящи максималния праг на отместване, при запазване на локалното състояние непроменено.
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

  // Създаване на часовник, базиран на системния стенен часовник, и напредване на базовия HlcTs.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Описание на интерфейсите

- `HlcTs`: смесен логически времеви печат, съставен от физически милисекунди и логически брояч, поддържащ `tick` и `merge`.
- `WallClock`: характеристика за източник на стенен часовник в милисекунди от ерата на Unix, с вграден системен стенен часовник `SysWallClock` и тестов `MockWallClock`.
- `HlcClock`: едноядрен смесен логически часовник с проверка на отместването чрез `max_drift_ms`, предлагащ `system`, `new`, `now`, `observe`, `last` и `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: стойността по подразби
- `HlcErr` и `HlcResult`: покриват типове грешки като превишаване на ограничението за дрейф, препълване на логическия брояч и невалидни прагове за дрейф.

## Зависимости

- [thiserror](https://crates.io/crates/thiserror)
