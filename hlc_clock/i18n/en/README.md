# hlc_clock

A monotonic hybrid logical clock library with physical drift upper-bound validation.

Provides lock-free, strictly monotonic timestamp generation and cross-node causal merging on a single core. When the system wall clock stalls or moves backward, it relies on a logical counter to maintain monotonic progression in the partial order, and rejects updating local state when the remote physical time exceeds a preset drift threshold or the logical counter overflows.

## Usage Example

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Create a hybrid logical clock based on a simulated wall clock.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Merge remote timestamps within the drift threshold, advancing the logical counter beyond the remote timestamp.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Reject remote timestamps exceeding the maximum drift threshold, leaving local state unchanged.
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

  // Create a clock based on the system wall clock and advance the underlying HlcTs.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms)?;
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## API Description

- `HlcTs`: A hybrid logical timestamp composed of physical milliseconds and a logical counter, supporting `tick` and `merge`.
- `WallClock`: A wall-clock source trait in Unix epoch milliseconds, with built-in `SysWallClock` for the system wall clock and `MockWallClock` for testing.
- `HlcClock`: A single-core hybrid logical clock with `max_drift_ms` drift validation, providing `system`, `new`, `now`, `observe`, `last`, and `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: The default maximum allowed physical clock drift in milliseconds between nodes.
- `HlcErr` and `HlcResult`: Error types covering drift limit exceeded, logical counter overflow, invalid drift threshold, etc.

## Dependencies

- [thiserror](https://crates.io/crates/thiserror)
