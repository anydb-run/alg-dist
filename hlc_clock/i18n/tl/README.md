# hlc_clock

Isang library ng monotonic na mixed logical clock na may pagsusuri sa itaas na hangganan ng physical drift.

Sa loob ng iisang core, nagbibigay ito ng lock-free at mahigpit na monotonic na pagbuo ng timestamp, pati na rin ng kakayahang pagsamahin ang causal na datos sa pagitan ng mga node. Kapag huminto o bumalik ang wall clock ng system, umaasa ito sa logical counter para mapanatili ang pagtaas ng partial order; kapag lumampas ang physical time sa malayong node sa itinakdang drift threshold o nag-overflow ang logical counter, tinatanggihan nito ang pag-update sa lokal na state.

## Halimbawa ng paggamit

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Gumawa ng mixed logical clock na nakabase sa simulated wall clock.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Pagsamahin ang mga timestamp mula sa malayong node kung nasa loob ng drift threshold; itulak ang logical counter nang lampas sa nanggaling sa malayo.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Tanggihan ang mga timestamp mula sa malayong node na lumampas sa maximum drift threshold, at panatilihing hindi nabago ang lokal na state.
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

  // Gumawa ng clock na nakabase sa system wall clock at itulak ang pinagbabatayang HlcTs.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Paliwanag sa interface

- `HlcTs`: Isang mixed logical timestamp na binubuo ng physical milliseconds at logical counter; sumusuporta sa `tick` at `merge`.
- `WallClock`: Isang feature para sa pinagmumulan ng Unix epoch milliseconds wall clock; may kasamang system wall clock na `SysWallClock` at test wall clock na `MockWallClock`.
- `HlcClock`: Isang single-core mixed logical clock na may pagsusuri sa drift gamit ang `max_drift_ms`; nagbibigay ng `system`, `new`, `now`, `observe`, `last`, at `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: Ang default na pinakamataas na pinapayagang physical clock drift sa millisecond sa pagitan ng mga node.
- `HlcErr` at `HlcResult`: Mga uri ng error na sumasaklaw sa paglampas sa drift limit, logical counter overflow, at hindi wastong drift threshold.

## Mga dependency

- [thiserror](https://crates.io/crates/thiserror)
