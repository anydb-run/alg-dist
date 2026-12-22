# hlc_clock

Knižnica monotónnych zmiešaných logických hodín s overovaním horného limitu fyzického posunu.

V rámci jedného jadra poskytuje bezblokovú generáciu striktne monotónnych časových pečiatok a kauzálne zlučovanie naprieč uzlami. Keď sa systémové nástenné hodiny zastavia alebo posunú dozadu, logické počítadlo udržiava rastúci čiastočný poriadok. Ak vzdialený fyzický čas prekročí vopred nastavený prah posunu alebo dôjde k preklopeniu logického počítadla, aktualizácia miestneho stavu sa odmietne.

## Príklad použitia

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Vytvorenie zmiešaných logických hodín založených na simulovaných nástenných hodinách.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Zlúčenie vzdialených časových pečiatok v rámci prahu posunu, logické počítadlo sa posunie nad úroveň vzdialeného času.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Odmietnutie vzdialených časových pečiatok, ktorých posun prekračuje maximálny prah, pričom miestny stav zostane nezmenený.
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

  // Vytvorenie hodín založených na systémových nástenných hodinách a posunutie podkladového HlcTs.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Popis rozhraní

- `HlcTs`: Zmiešaná logická časová pečiatka pozostávajúca z fyzického času v milisekundách a logického počítadla, podporujúca `tick` a `merge`.
- `WallClock`: Charakteristika zdroja nástenných hodín v milisekundách od Unix epochy; obsahuje systémové nástenné hodiny `SysWallClock` a testovacie `MockWallClock`.
- `HlcClock`: Jednojadrové zmiešané logické hodiny s overovaním posunu `max_drift_ms`, poskytujúce `system`, `new`, `now`, `observe`, `last` a `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: Výchozí maximálny povolený posun fyzických hodín medzi uzlami v milisekundách.
- `HlcErr` a `HlcResult`: Typy chýb zahŕňajúce prekročenie prahu posunu, preklopenie logického počítadla a neplatnú prahovú hodnotu posunu.

## Závislosti

- [thiserror](https://crates.io/crates/thiserror)
