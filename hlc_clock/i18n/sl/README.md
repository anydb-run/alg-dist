# hlc_clock

Knjižnica monotone mešane logične ure s preverjanjem zgornje meje fizičnega zdrska.

Na enem jedru zagotavlja brezključno in strogo monotono ustvarjanje časovnih žigov ter združevanje vzročnih odnosov med vozlišči. Ko sistemska stenska ura obstane ali se zavrne, logični števec ohranja naraščajoči delni vrstni red; kadar pa oddaljeni fizični čas preseže vnaprej nastavljen prag zdrska ali logični števec prekipi, posodobitev lokalnega stanja zavrne.

## Primer uporabe

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Ustvari mešano logično uro, ki temelji na simulirani stenski uri.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Združi oddaljene časovne žige znotraj praga zdrska in logični števec napreduje čez oddaljeni čas.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Zavrne oddaljene časovne žige, ki presegajo največji prag zdrska, lokalno stanje pa ostane nespremenjeno.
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

  // Ustvari uro, ki temelji na sistemski stenski uri, in napreduje z osnovnim HlcTs.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Opis vmesnikov

- `HlcTs`: mešani logični časovni žig, sestavljen iz fizičnih milisekund in logičnega števca, ki podpira `tick` in `merge`.
- `WallClock`: značilnost vira stenske ure v milisekundah od začetka dobe Unix; vključuje sistemsko stensko uro `SysWallClock` in testno `MockWallClock`.
- `HlcClock`: enojedrna mešana logična ura s preverjanjem zdrska `max_drift_ms`, ki zagotavlja `system`, `new`, `now`, `observe`, `last` in `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: privzeto največje dovoljeno fizično zamikanje med stenskima urama vozlišč v milisekundah.
- `HlcErr` in `HlcResult`: vrste napak, ki zajemajo prekoračitev praga zdrska, prekip logičnega števca in neveljavne pragove zdrska.

## Odvisnosti

- [thiserror](https://crates.io/crates/thiserror)
