# hlc_clock

Bibliotek for monotone hybrid logiske klokker med kontroll av øvre grense for fysisk drift.

Tilbyr låsfri og streng monoton generering av tidsstempler samt kausal sammenslåing mellom noder innenfor én kjerne. Når systemets vegur stopper eller spoles tilbake, sikrer den logiske telleren at verdien fortsetter å øke i henhold til en partiell ordning. Når den eksterne fysiske tiden overstiger den forhåndsdefinerte driftsgrensen, eller den logiske telleren overflyter, avslås oppdatering av den lokale tilstanden.

## Bruksempel

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Opprett en hybrid logisk klokke basert på en simulert vegur.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Slå sammen eksterne tidsstempler innenfor driftsgrensen, og øk den logiske telleren for å overstige den eksterne tiden.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Avvis eksterne tidsstempler som overstiger den maksimale driftsgrensen, og behold den lokale tilstanden uendret.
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

  // Opprett en klokke basert på systemets vegur, og flytt den underliggende HlcTs fremover.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Grensesnittbeskrivelse

- `HlcTs`: Et hybridt logisk tidsstempel bestående av fysiske millisekunder og en logisk teller. Støtter `tick` og `merge`.
- `WallClock`: En trekk for vegurkilde i millisekunder fra Unix-epoken, med innebygd systemvegur `SysWallClock` og testur `MockWallClock`.
- `HlcClock`: En hybrid logisk klokke for én kjerne med driftskontroll basert på `max_drift_ms`. Tilbyr `system`, `new`, `now`, `observe`, `last` og `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: Standardverdien for den maksimale fysiske klokkedriften mellom noder som tillates, i millisekunder.
- `HlcErr` og `HlcResult`: Feiltyper som dekker overskridelse av driftsgrenser, overflytting av den logiske telleren og ugyldige driftsgrenser.

## Avhengigheter

- [thiserror](https://crates.io/crates/thiserror)
