# hlc_clock

Biblioteka monotonicznych hybrydowych zegarów logicznych z weryfikacją fizycznego progu dryfu.

W obrębie jednego rdzenia zapewnia bezblokadowe generowanie ścisłych monotonicznych znaczników czasu oraz możliwość łączenia przyczynowego między węzłami. Gdy systemowy zegar ścienny zatrzymuje się lub cofa, licznik logiczny utrzymuje rosnący porządek częściowy; gdy zdalny czas fizyczny przekroczy z góry określony próg dryfu lub licznik logiczny przepełni się, aktualizacja lokalnego stanu zostaje odrzucona.

## Przykład użycia

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Utwórz hybrydowy zegar logiczny oparty na symulowanym zegarze ściennym.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Połącz zdalne znaczniki czasu mieszczące się w progu dryfu; licznik logiczny zwiększa wartość powyżej zdalnego.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Odrzuć zdalne znaczniki czasu przekraczające maksymalny próg dryfu, pozostawiając lokalny stan bez zmian.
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

  // Utwórz zegar oparty na systemowym zegarze ściennym i przesuwaj bazowy HlcTs.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Opis interfejsu

- `HlcTs`: Hybrydowy znacznik czasu logicznego składający się z milisekund fizycznych i licznika logicznego, obsługujący `tick` oraz `merge`.
- `WallClock`: Cecha źródła milisekund zegara ściennego opartego na epoce Unix; zawiera wbudowany systemowy zegar ścienny `SysWallClock` oraz testowy `MockWallClock`.
- `HlcClock`: Jednordzeniowy hybrydowy zegar logiczny z weryfikacją dryfu `max_drift_ms`, udostępniający `system`, `new`, `now`, `observe`, `last` oraz `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: Domyślna maksymalna liczba milisekund dozwolonego dryfu fizycznego między zegarami węzłów.
- `HlcErr` i `HlcResult`: Typy błędów obejmujące przekroczenie progu dryfu, przepełnienie licznika logicznego oraz nieprawidłowy próg dryfu.

## Zależności

- [thiserror](https://crates.io/crates/thiserror)
