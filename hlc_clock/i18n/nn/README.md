# hlc_clock

Eit bibliotek for monotone blanda logiske klokker med kontroll av øvre grense for fysisk drift.

Innefor éin kjerne tilbyr det låsfri generering av strengt monotone tidsstempel og kausal samanslåing mellom nodar. Når systemets vegggjeldande klokke stansar eller blir skrudd attende, held den logiske teljaren opp den aukande delordninga, og oppdatering av den lokale tilstanden blir avvist dersom den fysiske fjerntida overstig den førehandsinnstilte driftsgrensa eller den logiske teljaren overflyt.

## Brukareksempel

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Opprett ei blanda logisk klokke basert på ein simulert vegggjeldande klokke.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Slå saman fjern-tidsstempel innanfor driftsgrensa. Den logiske teljaren går forbi den fjerne tida.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Avvis fjern-tidsstempel som overstig den maksimale driftsgrensa. Den lokale tilstanden er uendra.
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

  // Opprett ei klokke basert på systemets vegggjeldande klokke og før den underliggjande HlcTs framover.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Grensesnittskildring

- `HlcTs`: Eit blanda logisk tidsstempel beståande av fysiske millisekund og ein logisk teljar, støttar `tick` og `merge`.
- `WallClock`: Ei kjenneteikn for vegggjeldande klokkekjelde i millisekund frå Unix-epoken, med innebygd systemklokke `SysWallClock` og testklokke `MockWallClock`.
- `HlcClock`: Ei monokjernedriven blanda logisk klokke med driftskontroll via `max_drift_ms`, tilbyr `system`, `new`, `now`, `observe`, `last` og `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: Forvaltande maksimale tillatne fysiske klokkedrift mellom nodar, i millisekund.
- `HlcErr` og `HlcResult`: Feiltypar som dekkjer driftsoverskriding, overflyt av den logiske teljaren og ugyldige driftsgrenser.

## Avhengingar

- [thiserror](https://crates.io/crates/thiserror)
