# hlc_clock

En monotont hybrid logisk klokbibliotek med validering af øvre grænse for fysisk drift.

Inden for en enkelt kerne leveres låsfri, strengt monoton generering af tidsstempler samt kausal sammenlægning mellem noder. Når systemets vægklokke standser eller køres tilbage, opretholdes den partielle orden ved hjælp af en logisk tæller, og opdatering af den lokale tilstand afvises, når den fysiske tid på en fjern node overstiger den forudindstillede driftstærskel eller den logiske tæller løber over.

## Brugseksempel

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Opretter en hybrid logisk klokke baseret på en simuleret vægklokke.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Sammenlægger fjerne tidsstempler inden for driftstærsklen; den logiske tæller rykkes frem forbi den fjerne værdi.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Afviser fjerne tidsstempler, der overstiger den maksimale driftstærskel; den lokale tilstand forbliver uændret.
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

  // Opretter en klokke baseret på systemets vægklokke og rykker den underliggende HlcTs frem.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Grænsefladebeskrivelse

- `HlcTs`: Et hybridt logisk tidsstempel bestående af fysiske millisekunder og en logisk tæller, der understøtter `tick` og `merge`.
- `WallClock`: En trait for kilde til vægklokke i millisekunder fra Unix-æraen; indeholder systemvægklokken `SysWallClock` og testvægklokken `MockWallClock`.
- `HlcClock`: En hybrid logisk klokke til en enkelt kerne med driftvalidering via `max_drift_ms`, som tilbyder `system`, `new`, `now`, `observe`, `last` og `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: Den standardmæssigt tilladte maksimale fysiske klokkedrift i millisekunder mellem noder.
- `HlcErr` og `HlcResult`: Fejltyper, der dækker drift overstiger grænsen, overløb af den logiske tæller og ugyldige driftstærskler.

## Afhængigheder

- [thiserror](https://crates.io/crates/thiserror)
