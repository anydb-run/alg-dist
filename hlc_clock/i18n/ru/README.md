# hlc_clock

Библиотека монотонных смешанных логических часов с проверкой верхнего предела физического дрейфа.

Обеспечивает внутри одного ядра безблокировочную генерацию строго монотонных временных меток и возможность причинно-следственного объединения между узлами. При остановке или откате системных часов логический счётчик поддерживает возрастающий частичный порядок, а при превышении удалённым физическим временем заданного порога дрейфа или переполнении логического счётчика обновление локального состояния отклоняется.

## Пример использования

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Создаём смешанные логические часы на основе симулируемых системных часов.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Объединяем удалённые временные метки в пределах порога дрейфа и продвигаем логический счётчик выше удалённого значения.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Отклоняем удалённые временные метки, превышающие максимальный порог дрейфа, и сохраняем локальное состояние без изменений.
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

  // Создаём часы на основе системных часов и продвигаем базовый HlcTs.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Описание интерфейсов

- `HlcTs`: смешанная логическая временная метка, состоящая из физических миллисекунд и логического счётчика; поддерживает методы `tick` и `merge`.
- `WallClock`: источник системных часов в миллисекундах от эпохи Unix; включает встроенные системные часы `SysWallClock` и тестовые часы `MockWallClock`.
- `HlcClock`: однопоточные смешанные логические часы с проверкой дрейфа `max_drift_ms`; предоставляют методы `system`, `new`, `now`, `observe`, `last` и свойство `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: допустимое по умолчанию максимальное значение физического дрейфа между узлами в миллисекундах.
- `HlcErr` и `HlcResult`: типы ошибок, охватывающие превышение порога дрейфа, переполнение логического счётчика, некорректный порог дрейфа и другие случаи.

## Зависимости

- [thiserror](https://crates.io/crates/thiserror)
