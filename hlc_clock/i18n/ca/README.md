# hlc_clock

Biblioteca de rellotges lògics híbrids monotònics amb verificació del límit superior de desviació física.

Proporciona, dins d'un únic nucli, generació de marques de temps sense bloquejos estrictament monotònica i fusió causal entre nodes. Quan el rellotge de paret del sistema s'atura o retrocedeix, manté un augment del prediure mitjançant un comptador lògic; rebutja l'actualització de l'estat local quan el temps físic remot supera el llindar de desviació predefinit o el comptador lògic es desborda.

## Exemple d'ús

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Crea un rellotge lògic híbrid basat en un rellotge de paret simulat.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Fusiona les marques de temps remotes dins del llindar de desviació; el comptador lògic avança més enllà del remot.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Rebutja les marques de temps remotes que superin el llindar màxim de desviació; l'estat local roman inalterat.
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

  // Crea un rellotge basat en el rellotge de paret del sistema i fa avançar l'HlcTs subjacent.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Descripció de les interfícies

- `HlcTs`: marca de temps lògica híbrida formada per mil·lisegons físics i un comptador lògic; admet `tick` i `merge`.
- `WallClock`: traat de font de mil·lisegons de rellotge de paret basat en l'època Unix; inclou el rellotge de paret del sistema `SysWallClock` i el de proves `MockWallClock`.
- `HlcClock`: rellotge lògic híbrid d'un únic nucli amb verificació de desviació `max_drift_ms`; ofereix `system`, `new`, `now`, `observe`, `last` i `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: nombre predeterminat màxim de mil·lisegons de desviació física permesa entre nodes.
- `HlcErr` i `HlcResult`: tipus d'error que cobreixen el llindar de desviació superat, el desbordament del comptador lògic i els llindars de desviació invàlids, entre d'altres.

## Dependències

- [thiserror](https://crates.io/crates/thiserror)
