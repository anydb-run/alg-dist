# hlc_clock

Бібліотека монотонного гібридного логічного годинника з перевіркою верхньої межі фізичного дрейфу.

У межах одного ядра забезпечує безблокувальну генерацію строго монотонних міток часу та міжвузлове об'єднання причинно-наслідкових зв'язків. Коли системний годинник реального часу зупиняється або йде назад, для підтримання зростання часткового порядку використовується логічний лічильник, а в разі перевищення віддаленим фізичним часом заданого порогу дрейфу або переповнення логічного лічильника оновлення локального стану відхиляється.

## Приклад використання

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Створити гібридний логічний годинник на основі змодельованого годинника реального часу.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Об'єднати віддалену мітку часу в межах порогу дрейфу, просунувши логічний лічильник понад віддалене значення.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Відхилити віддалену мітку часу, що перевищує максимальний поріг дрейфу, залишивши локальний стан без змін.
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

  // Створити годинник на основі системного годинника реального часу та просунути базовий HlcTs.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Опис інтерфейсу

- `HlcTs`: гібридна логічна мітка часу, що складається з фізичних мілісекунд і логічного лічильника; підтримує `tick` та `merge`.
- `WallClock`: ознака джерела часу реального часу в мілісекундах від епохи Unix; вбудовано системний годинник `SysWallClock` і тестовий `MockWallClock`.
- `HlcClock`: одноядерний гібридний логічний годинник із перевіркою дрейфу `max_drift_ms`; надає `system`, `new`, `now`, `observe`, `last` та `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: типова максимально дозволена кількість мілісекунд фізичного дрейфу годинників між вузлами.
- `HlcErr` та `HlcResult`: типи помилок, що охоплюють перевищення межі дрейфу, переповнення логічного лічильника, недійсний поріг дрейфу тощо.

## Залежності

- [thiserror](https://crates.io/crates/thiserror)
