# auto_conc

An adaptive concurrency scheduler for multi-interface, multi-token concurrent calls, running on the [hio](https://docs.rs/hio) single-core async runtime.

The actual rate-limit thresholds of upstream services often shift dynamically over time and across key quotas; a fixed concurrency level either wastes throughput or repeatedly trips the limiter.

`auto_conc` independently probes the concurrency ceiling for each slot starting from `1`, smoothly adjusts the window based on time-to-first-token trends and response outcomes, and switches or isolates slots upon rate limiting or permanent failure.

## Usage

On Linux, `hio/uring` is enabled by default. If the application also enables `hio/epoll` and the kernel or container disables `io_uring`, the runtime automatically falls back to `epoll`. To use `epoll` exclusively, the application must disable the default features of this library and `hio`, and enable `hio/epoll`.

```rust
//! Adaptive single-slot scheduling demo: acquire a lease, report time-to-first-byte, handle rate-limit cooldown, and read a snapshot
//!
//! cargo run -p auto_conc --example sim

use std::{num::NonZeroU16, time::Duration};

use auto_conc::{Acquire, Cfg, Hub, Outcome, Prio, SlotSet};

#[hio::main]
async fn main() {
  let hub = Hub::with_cfg(
    2,
    Cfg {
      max_conc: NonZeroU16::new(64).unwrap(),
      ..Cfg::default()
    },
  );
  let mut avoid = SlotSet::new(2);

  // Acquire the first available slot with New priority
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Report first-byte latency promptly when the first valid response data is received
    lease.on_first_byte(Duration::from_millis(120));
    // Simulate the slot hitting a 429 rate limit and obtain the suggested cooldown duration
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // On retry, skip cooled slots and immediately schedule onto another healthy slot
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::Retry, &avoid).await {
    let slot = lease.slot();
    lease.on_first_byte(Duration::from_millis(90));
    lease.settle(Outcome::Ok { tok: 420 });
    println!("retry succeeded on slot {slot}");
  }

  let snap = hub.snap();
  println!("peak={} cap={} tok={}", snap.peak, snap.cap, snap.tok);
}
```

Run example:

```bash
cargo run -p auto_conc --example sim
```

## Interfaces

### Hub

Multi-slot adaptive concurrency scheduling hub.

- `Hub::new(slot_cnt, max_conc)`: Create a scheduler with default parameters, the specified slot count, and a global concurrency ceiling
- `Hub::with_cfg(slot_cnt, cfg)`: Create a scheduler with a custom `Cfg`
- `acquire(prio, avoid)`: Acquire a lease on an available slot by priority, skipping slots listed in `avoid`; returns `Acquire`
- `snap()`: Return a global aggregate snapshot `HubSnap` (current concurrency, in-flight count, current window and `cap`, historical peak, queued count, live slot count, cumulative tokens)
- `slot_snap(slot)`: Return the `SlotSnap` snapshot for the specified slot

### Cfg and DEFAULT_MAX

Scheduler parameter configuration:

- `DEFAULT_MAX`: Default global concurrency ceiling of `4096` (a single slot still starts probing from `1`)
- `max_conc`: Global concurrency ceiling
- `probe_step`: minimum window-growth interval when data is confirmed and healthy (default `1s`; set to `0` to grow the window purely on first-byte arrival cadence)
- `base_cool` / `max_cool`: Base and cap durations for rate-limit cooldown (default `1s` to `30s`)
- `pace_gap`: Minimum spacing between consecutive dispatches on the same slot (default `25ms`)

### Acquire and Lease

- `Acquire::Lease(lease)`: the acquired slot lease; `slot()` returns the slot index, `on_first_byte(ttft)` refreshes the latency baseline and unlocks fast-start window growth upon receiving the first response data, `settle(outcome)` settles the current request and returns a cooldown hint
- `Acquire::Exhausted`: Live slots exist, but all are covered by `avoid`
- `Acquire::AllDead`: All slots are permanently disabled (or the slot count is `0`)

A `Lease` dropped before `settle` is called automatically reclaims its quota as `Outcome::Abort`.

### Outcome

Request settlement feedback:

- `Outcome::Ok { tok }`: Request succeeded; cumulative token count updated
- `Outcome::Congest { severity, retry_after, tok }`: Rate limiting, overload, or network jitter; triggers window backoff and cooldown
- `Outcome::Abort`: Local cancellation or non-congestion failure; reclaims the slot without shrinking the window
- `Outcome::Dead { code }`: Authentication or quota permanently invalidated (e.g., HTTP 401–403); permanently isolates the slot

### Prio, Phase, and SlotSet

- `Prio`: Three-level strict priority for the request queue, in order: `Retry`, `Cont` (multi-turn continuation), and `New` (new task)
- `Phase`: Slot congestion phases, including `Idle`, `Fast` (fast start), `Probe`, `Cruise`, `Cool`, `Recover`, and `Dead`
- `SlotSet`: A compact bitmask recording slots already attempted for a single request; fully inlined with no heap allocation for `<= 64` slots

## Mechanism

- Data-driven fast start: each slot enters the `Fast` phase after issuing its first request from `Idle`, starting at `1` and keeping at most `1` in-flight request without valid data yet; a `+1` and release of the next concurrency occurs only when first response data is received and the interval since last window growth is at least `probe_step` (default `1` s, settable to `0`), until the first congestion or error is observed
- Flow-anchored backoff: In the `Fast` phase, any transient error or subsequent congestion immediately terminates fast start and triggers backoff; concurrent errors in the same generation reduce the window only once, with the floor anchored to the count of in-flight requests that have received their first response data, preventing cascading avalanche window shrinkage
- Single-probe recovery: After cooldown ends, enter the `Recover` phase, releasing only `1` unacknowledged request to verify upstream recovery; upon receiving the first response data, transition to `Cruise` and unlock the full window
- Three-level O(1) queues and a single timer: Slot slabs and a single timed wakeup are used; dropping a task's Future on cancellation or timeout is an O(1) removal with no background leaks
