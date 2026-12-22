# hlc_clock

’n Monotone gemengde logiese klokbiblioteek met fisiese afwykingsbopergrensvalidering.

Binne ’n enkele kern bied dit sluitvrye, streng monotone tydstempelgenerering en kousale samesmelting tussen nodusse. Wanneer die stelsel se muurklok stilstaan of terugspoel, handhaaf dit ’n partiële ordening deur op ’n logiese teller staat te maak. Wanneer die fisiese tyd op ’n afstandsknooppunt die voorafbepaalde afwykingsgrens oorskry of die logiese teller oorloop, weier dit om die plaaslike toestand by te werk.

## Gebruiksvoorbeeld

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Skep ’n gemengde logiese klok gebaseer op ’n gesimuleerde muurklok.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Smelt afstandstydstempels binne die afwykingsgrens saam en laat die logiese teller dié van die afstandsknooppunt oorskry.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Weier afstandstydstempels wat die maksimum afwykingsgrens oorskry, en hou die plaaslike toestand onveranderd.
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

  // Skep ’n klok gebaseer op die stelsel se muurklok en vorder die onderliggende HlcTs vorentoe.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Oorsig van die koppelvlak

- `HlcTs`: ’n Gemengde logiese tydstempel wat uit fisiese millisekondes en ’n logiese teller bestaan en `tick` en `merge` ondersteun.
- `WallClock`: ’n Kenmerk van die Unix-epog se millisekundemuurklokbron; sluit die stelselmuurklok `SysWallClock` en die toetsmuurklok `MockWallClock` in.
- `HlcClock`: ’n Enkelkern-gemengde logiese klok met `max_drift_ms`-afwykingsvalidering; bied `system`, `new`, `now`, `observe`, `last` en `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: Die verstektoegestane maksimum fisiese klokafwyking tussen knooppunte in millisekondes.
- `HlcErr` en `HlcResult`: Fouttipes wat oorskryding van die afwykingsgrens, logiese telleroorloop en ongeldige afwykingsgrense dek.

## Afhanklikhede

- [thiserror](https://crates.io/crates/thiserror)
