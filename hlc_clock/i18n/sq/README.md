# hlc_clock

Bibliotekë e orës logjike të përzier, monotone, me verifikim të kufirit të sipërm të driftit fizik.

Ofron brenda një bërthame gjenerim pa kyçje të vulave kohore striktisht monotone dhe aftësi bashkimi shkakësor ndërmjet nyjeve. Kur ora e sistemit ndalet ose kthehet prapa, mbështetet te numëruesi logjik për të ruajtur rritjen e rendit të pjesshëm; kur koha fizike e largët tejkalon pragun e paracaktuar të driftit ose numëruesi logjik depërmbushet, refuzon përditësimin e gjendjes vendore.

## Shembull përdorimi

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Krijoni një orë logjike të përzier bazuar në një orë të simuluar të sistemit.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Bashkoni vula kohore të largëta brenda pragut të driftit; numëruesi logjik përparon duke e tejkaluar atë të largëtën.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Refuzoni vula kohore të largëta që tejkalojnë pragun maksimal të driftit, ndërsa gjendja vendore mbetet e pandryshuar.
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

  // Krijoni një orë bazuar në orën e sistemit dhe përparoni HlcTs-në themelore.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Përshkrimi i ndërfaqes

- `HlcTs`: Vulë kohore logjike e përzier, e përbërë nga milisekonda fizike dhe numëruesi logjik; mbështet `tick` dhe `merge`.
- `WallClock`: Karakteristikë e burimit të orës së sistemit në milisekonda nga epoka Unix; përfshin orën e sistemit `SysWallClock` dhe `MockWallClock` për testim.
- `HlcClock`: Orë logjike e përzier me një bërthamë, me verifikim drifti `max_drift_ms`; ofron `system`, `new`, `now`, `observe`, `last` dhe `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: Vlera parazgjedhje e driftit maksimal të lejuar në milisekonda ndërmjet orëve fizike të nyjeve.
- `HlcErr` dhe `HlcResult`: Mbulojnë lloje gabimesh si tejkalimi i driftit, depërmbushja e numëruesit logjik dhe pragu i paligjshëm i driftit.

## Varësi

- [thiserror](https://crates.io/crates/thiserror)
