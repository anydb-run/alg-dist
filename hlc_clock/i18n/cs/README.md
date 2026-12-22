# hlc_clock

Knihovna monotónních smíšených logických hodin s ověřením horní meze fyzického posunu.

Uvnitř jednoho jádra poskytuje bezblokovou generaci striktně monotónních časových razítek a schopnost kauzálního slučování mezi uzly. Když se systémové nástěnné hodiny zastaví nebo posunou zpět, logický čítač udržuje vzestupný částečný řád. Pokud vzdálený fyzický čas překročí nastavený práh posunu nebo dojde k přetečení logického čítače, aktualizace místního stavu je odmítnuta.

## Příklad použití

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Vytvoření smíšených logických hodin založených na simulovaných nástěnných hodinách.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Sloučení vzdálených časových razítek v rámci prahu posunu a posunutí logického čítače za vzdálený čas.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Odmítnutí vzdálených časových razítek překračujících maximální práh posunu a zachování místního stavu beze změn.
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

  // Vytvoření hodin založených na systémových nástěnných hodinách a posunutí podkladového HlcTs.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Popis rozhraní

- `HlcTs`: Smíšené logické časové razítko tvořené fyzickým časem v milisekundách a logickým čítačem, podporující metody `tick` a `merge`.
- `WallClock`: Charakteristika zdroje nástěnných hodin udávající milisekundy od epochy Unixu; zahrnuje systémové nástěnné hodiny `SysWallClock` a testovací `MockWallClock`.
- `HlcClock`: Jednojádrové smíšené logické hodiny s ověřováním posunu `max_drift_ms`, poskytující metody `system`, `new`, `now`, `observe`, `last` a `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: Výchozí maximální povolený posun fyzických hodin mezi uzly v milisekundách.
- `HlcErr` a `HlcResult`: Typy chyb zahrnující překročení prahu posunu, přetečení logického čítače a neplatné prahy posunu.

## Závislosti

- [thiserror](https://crates.io/crates/thiserror)
