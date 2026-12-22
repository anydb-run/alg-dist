# hlc_clock

ಭೌತಿಕ ಡ್ರಿಫ್ಟ್ ಮೇಲ್ಮಿತಿ ಪರಿಶೀಲನೆಯನ್ನು ಹೊಂದಿರುವ ಏಕತಾನ ಮಿಶ್ರ ತಾರ್ಕಿಕ ಕ್ಲಾಕ್ ಲೈಬ್ರರಿ.

ಏಕ-ಕೋರ್‌ನೊಳಗೆ ಲಾಕ್‌ರಹಿತ, ಕಟ್ಟುನಿಟ್ಟಾಗಿ ಏಕತಾನವಾದ ಟೈಮ್‌ಸ್ಟ್ಯಾಂಪ್ ಉತ್ಪಾದನೆ ಮತ್ತು ನೋಡ್‌ಗಳ ನಡುವಿನ ಕಾರಣಾತ್ಮಕ ವಿಲೀನ ಸಾಮರ್ಥ್ಯವನ್ನು ಒದಗಿಸುತ್ತದೆ. ಸಿಸ್ಟಮ್‌ನ ವಾಲ್ ಕ್ಲಾಕ್ ನಿಂತುಹೋದಾಗ ಅಥವಾ ಹಿಂದಕ್ಕೆ ಸರಿದಾಗ, ತಾರ್ಕಿಕ ಕೌಂಟರ್‌ನ ನೆರವಿನಿಂದ ಭಾಗಶ್ರೇಯತೆಯ ಏರಿಕೆಯನ್ನು ಕಾಯ್ದುಕೊಳ್ಳುತ್ತದೆ; ದೂರದ ಭೌತಿಕ ಸಮಯವು ಪೂರ್ವನಿಗದಿತ ಡ್ರಿಫ್ಟ್ ಮಿತಿಯನ್ನು ಮೀರಿದಾಗ ಅಥವಾ ತಾರ್ಕಿಕ ಕೌಂಟರ್ ಓವರ್‌ಫ್ಲೋ ಆದಾಗ ಸ್ಥಳೀಯ ಸ್ಥಿತಿಯ ನವೀಕರಣವನ್ನು ನಿರಾಕರಿಸುತ್ತದೆ.

## ಬಳಕೆ ಉದಾಹರಣೆ

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // ಅನುಕರಿತ ವಾಲ್ ಕ್ಲಾಕ್ ಆಧಾರಿತ ಮಿಶ್ರ ತಾರ್ಕಿಕ ಕ್ಲಾಕ್ ಅನ್ನು ಸೃಷ್ಟಿಸಿ.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // ಡ್ರಿಫ್ಟ್ ಮಿತಿಯೊಳಗಿರುವ ದೂರದ ಟೈಮ್‌ಸ್ಟ್ಯಾಂಪ್‌ಗಳನ್ನು ವಿಲೀನಗೊಳಿಸಿ, ತಾರ್ಕಿಕ ಕೌಂಟರ್ ಅನ್ನು ದೂರದ ಮೌಲ್ಯವನ್ನು ಮೀರುವಂತೆ ಮುಂದುವರಿಸಿ.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // ಗರಿಷ್ಠ ಡ್ರಿಫ್ಟ್ ಮಿತಿಯನ್ನು ಮೀರಿದ ದೂರದ ಟೈಮ್‌ಸ್ಟ್ಯಾಂಪ್‌ಗಳನ್ನು ನಿರಾಕರಿಸಿ, ಸ್ಥಳೀಯ ಸ್ಥಿತಿಯನ್ನು ಬದಲಾಯಿಸದೆ ಉಳಿಸಿ.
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

  // ಸಿಸ್ಟಮ್ ವಾಲ್ ಕ್ಲಾಕ್ ಆಧಾರಿತ ಕ್ಲಾಕ್ ಅನ್ನು ಸೃಷ್ಟಿಸಿ ಮತ್ತು ಅಡಿಯಲ್ಲಿರುವ HlcTs ಅನ್ನು ಮುಂದುವರಿಸಿ.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## ಇಂಟರ್‌ಫೇಸ್ ವಿವರಣೆ

- `HlcTs`: ಭೌತಿಕ ಮಿಲಿಸೆಕೆಂಡ್‌ಗಳು ಮತ್ತು ತಾರ್ಕಿಕ ಕೌಂಟರ್‌ನಿಂದ ಕೂಡಿದ ಮಿಶ್ರ ತಾರ್ಕಿಕ ಟೈಮ್‌ಸ್ಟ್ಯಾಂಪ್; `tick` ಮತ್ತು `merge` ಅನ್ನು ಬೆಂಬಲಿಸುತ್ತದೆ.
- `WallClock`: Unix ಎಪೋಕ್ ಮಿಲಿಸೆಕೆಂಡ್‌ಗಳ ವಾಲ್ ಕ್ಲಾಕ್ ಮೂಲದ ಗುಣಲಕ್ಷಣ; ಅಂತರ್ನಿರ್ಮಿತವಾಗಿ ಸಿಸ್ಟಮ್ ವಾಲ್ ಕ್ಲಾಕ್ `SysWallClock` ಮತ್ತು ಪರೀಕ್ಷೆಗಾಗಿ `MockWallClock` ಅನ್ನು ಹೊಂದಿದೆ.
- `HlcClock`: `max_drift_ms` ಡ್ರಿಫ್ಟ್ ಪರಿಶೀಲನೆಯನ್ನು ಹೊಂದಿರುವ ಏಕ-ಕೋರ್ ಮಿಶ್ರ ತಾರ್ಕಿಕ ಕ್ಲಾಕ್; `system`, `new`, `now`, `observe`, `last` ಮತ್ತು `max_drift_ms` ಅನ್ನು ಒದಗಿಸುತ್ತದೆ.
- `DEFAULT_MAX_DRIFT_MS`: ನೋಡ್‌ಗಳ ನಡುವೆ ಡಿಫಾಲ್ಟ್ ಆಗಿ ಅನುಮತಿಸಲಾಗುವ ಗರಿಷ್ಠ ಭೌತಿಕ ಕ್ಲಾಕ್ ಡ್ರಿಫ್ಟ್‌ನ ಮಿಲಿಸೆಕೆಂಡ್ ಸಂಖ್ಯೆ.
- `HlcErr` ಮತ್ತು `HlcResult`: ಡ್ರಿಫ್ಟ್ ಮಿತಿ ಮೀರುವಿಕೆ, ತಾರ್ಕಿಕ ಕೌಂಟರ್ ಓವರ್‌ಫ್ಲೋ ಮತ್ತು ಅಕ್ರಮ ಡ್ರಿಫ್ಟ್ ಮಿತಿಗಳಂತಹ ದೋಷ ಪ್ರಕಾರಗಳನ್ನು ಒಳಗೊಂಡಿವೆ.

## ಅವಲಂಬನೆಗಳು

- [thiserror](https://crates.io/crates/thiserror)
