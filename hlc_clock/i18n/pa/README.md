# hlc_clock

ਭੌਤਿਕ ਡ੍ਰਿਫ਼ਟ ਦੀ ਉੱਪਰੀ ਸੀਮਾ ਦੀ ਜਾਂਚ ਵਾਲੀ ਮੋਨੋਟੋਨਿਕ ਮਿਕਸਡ ਲੌਜਿਕ ਕਲਾਕ ਲਾਇਬ੍ਰੇਰੀ।

ਇੱਕੋ ਕੋਅਰ ਦੇ ਅੰਦਰ ਲੌਕ-ਮੁਕਤ, ਸਖ਼ਤ ਮੋਨੋਟੋਨਿਕ ਟਾਈਮਸਟੈਂਪ ਜਨਰੇਸ਼ਨ ਅਤੇ ਕ੍ਰਾਸ-ਨੋਡ ਕਾਰਣ ਕੰਬਾਈਨੇਸ਼ਨ ਦੀ ਸਮਰੱਥਾ ਪ੍ਰਦਾਨ ਕਰਦੀ ਹੈ। ਜਦੋਂ ਸਿਸਟਮ ਵਾਲ-ਕਲਾਕ ਰੁਕ ਜਾਂਦੀ ਹੈ ਜਾਂ ਪਿੱਛੇ ਚਲੀ ਜਾਂਦੀ ਹੈ, ਤਾਂ ਇਹ ਲੌਜਿਕ ਕਾਊਂਟਰ ਦੇ ਸਹਾਰੇ ਪਾਰਸ਼ਲ ਆਰਡਰ ਨੂੰ ਵਧਦਾ ਰੱਖਦੀ ਹੈ; ਅਤੇ ਜਦੋਂ ਦੂਰਸਥ ਭੌਤਿਕ ਸਮਾਂ ਪਹਿਲਾਂ ਤੋਂ ਨਿਰਧਾਰਤ ਡ੍ਰਿਫ਼ਟ ਸੀਮਾ ਤੋਂ ਵੱਧ ਜਾਂਦਾ ਹੈ ਜਾਂ ਲੌਜਿਕ ਕਾਊਂਟਰ ਓਵਰਫ਼ਲੋ ਹੋ ਜਾਂਦਾ ਹੈ, ਤਾਂ ਸਥਾਨਕ ਸਥਿਤੀ ਨੂੰ ਅੱਪਡੇਟ ਕਰਨ ਤੋਂ ਇਨਕਾਰ ਕਰਦੀ ਹੈ।

## ਵਰਤੋਂ ਦੀ ਉਦਾਹਰਨ

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // ਸਿਮੂਲੇਟ ਕੀਤੀ ਵਾਲ-ਕਲਾਕ 'ਤੇ ਆਧਾਰਿਤ ਮਿਕਸਡ ਲੌਜਿਕ ਕਲਾਕ ਬਣਾਓ।
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // ਡ੍ਰਿਫ਼ਟ ਸੀਮਾ ਦੇ ਅੰਦਰ ਦੇ ਦੂਰਸਥ ਟਾਈਮਸਟੈਂਪ ਮਰਜ ਕਰੋ, ਲੌਜਿਕ ਕਾਊਂਟਰ ਦੂਰਸਥ ਸਮੇਂ ਤੋਂ ਅੱਗੇ ਵਧਾਓ।
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // ਅਧਿਕਤਮ ਡ੍ਰਿਫ਼ਟ ਸੀਮਾ ਤੋਂ ਵੱਧ ਦੇ ਦੂਰਸਥ ਟਾਈਮਸਟੈਂਪ ਰੱਦ ਕਰੋ, ਅਤੇ ਸਥਾਨਕ ਸਥਿਤੀ ਅਣਬਦਲੀ ਰਹੇ।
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

  // ਸਿਸਟਮ ਵਾਲ-ਕਲਾਕ 'ਤੇ ਆਧਾਰਿਤ ਕਲਾਕ ਬਣਾਓ ਅਤੇ ਅਧੋਲੀ HlcTs ਨੂੰ ਅੱਗੇ ਵਧਾਓ।
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## ਇੰਟਰਫੇਸ ਦਾ ਵੇਰਵਾ

- `HlcTs`: ਭੌਤਿਕ ਮਿਲੀਸਕਿੰਟਾਂ ਅਤੇ ਲੌਜਿਕ ਕਾਊਂਟਰ ਤੋਂ ਬਣਿਆ ਮਿਕਸਡ ਲੌਜਿਕ ਟਾਈਮਸਟੈਂਪ, ਜੋ `tick` ਅਤੇ `merge` ਨੂੰ ਸਪੋਰਟ ਕਰਦਾ ਹੈ।
- `WallClock`: Unix ਯੁੱਗ ਦੇ ਮਿਲੀਸਕਿੰਟਾਂ ਵਾਲੀ ਵਾਲ-ਕਲਾਕ ਸਰੋਤ ਵਿਸ਼ੇਸ਼ਤਾ, ਜਿਸ ਵਿੱਚ ਅੰਦਰੂਨੀ ਸਿਸਟਮ ਵਾਲ-ਕਲਾਕ `SysWallClock` ਅਤੇ ਟੈਸਟ ਲਈ `MockWallClock` ਸ਼ਾਮਲ ਹਨ।
- `HlcClock`: `max_drift_ms` ਡ੍ਰਿਫ਼ਟ ਜਾਂਚ ਵਾਲੀ ਇੱਕ-ਕੋਅਰ ਮਿਕਸਡ ਲੌਜਿਕ ਕਲਾਕ, ਜੋ `system`, `new`, `now`, `observe`, `last` ਅਤੇ `max_drift_ms` ਪ੍ਰਦਾਨ ਕਰਦੀ ਹੈ।
- `DEFAULT_MAX_DRIFT_MS`: ਨੋਡਾਂ ਵਿਚਕਾਰ ਭੌਤਿਕ ਕਲਾਕਾਂ ਦੇ ਡ੍ਰਿਫ਼ਟ ਲਈ ਡਿਫਾਲਟ ਤੌਰ 'ਤੇ ਅਨੁਮਤ ਅਧਿਕਤਮ ਮਿਲੀਸਕਿੰਟਾਂ ਦੀ ਸੰਖਿਆ।
- `HlcErr` ਅਤੇ `HlcResult`: ਡ੍ਰਿਫ਼ਟ ਸੀਮਾ ਤੋਂ ਵੱਧ ਜਾਣ, ਲੌਜਿਕ ਕਾਊਂਟਰ ਓਵਰਫ਼ਲੋ ਹੋਣ ਅਤੇ ਅਵੈਧ ਡ੍ਰਿਫ਼ਟ ਸੀਮਾ ਵਰਗੀਆਂ ਤਰੁੱਟੀ ਕਿਸਮਾਂ ਨੂੰ ਕਵਰ ਕਰਦੇ ਹਨ।

## ਨਿਰਭਰਤਾਵਾਂ

- [thiserror](https://crates.io/crates/thiserror)
