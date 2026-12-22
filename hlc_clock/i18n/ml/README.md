# hlc_clock

ഭൗതിക ഡ്രിഫ്റ്റ് ഉപരിപരിധി പരിശോധനയുള്ള മോണോട്ടോണിക് ഹൈബ്രിഡ് ലോജിക്കൽ ക്ലോക്ക് ലൈബ്രറി.

ഒറ്റ കോറിനുള്ളിൽ ലോക്ക്-രഹിതമായ കർശന മോണോട്ടോണിക് ടൈംസ്റ്റാമ്പ് ഉത്പാദനവും നോഡുകൾ തമ്മിലുള്ള കാരണബന്ധപരമായ സംയോജനവും നൽകുന്നു. സിസ്റ്റം വാൾക്ലോക്ക് നിശ്ചലമാകുകയോ പിന്നോട്ട് മാറുകയോ ചെയ്യുമ്പോൾ ലോജിക്കൽ കൗണ്ടർ വഴി പാർഷ്യൽ ഓർഡറിൽ ക്രമേണ വർധനവും നിലനിർത്തുന്നു; അകലെയുള്ള നോഡിന്റെ ഭൗതിക സമയം മുൻകൂട്ടി നിശ്ചയിച്ച ഡ്രിഫ്റ്റ് പരിധി കവിയുകയോ ലോജിക്കൽ കൗണ്ടർ ഓവർഫ്ലോ ആകുകയോ ചെയ്യുമ്പോൾ പ്രാദേശിക സ്റ്റേറ്റിന്റെ അപ്ഡേറ്റ് നിരസിക്കുന്നു.

## ഉപയോഗ ഉദാഹരണം

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // സിമുലേറ്റഡ് വാൾക്ലോക്കിനെ അടിസ്ഥാനമാക്കിയുള്ള ഹൈബ്രിഡ് ലോജിക്കൽ ക്ലോക്ക് സൃഷ്ടിക്കുക.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // ഡ്രിഫ്റ്റ് പരിധിക്കുള്ളിലുള്ള അകലെയുള്ള നോഡുകളുടെ ടൈംസ്റ്റാമ്പുകൾ സംയോജിപ്പിക്കുകയും ലോജിക്കൽ കൗണ്ടർ അകലെയുള്ള നോഡിനെ കവിയുന്നതുവരെ മുന്നോട്ടുകൊണ്ടുപോകുകയും ചെയ്യുക.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // പരമാവധി ഡ്രിഫ്റ്റ് പരിധി കവിയുന്ന അകലെയുള്ള നോഡുകളുടെ ടൈംസ്റ്റാമ്പുകൾ നിരസിക്കുകയും പ്രാദേശിക സ്റ്റേറ്റ് മാറ്റമില്ലാതെ നിലനിർത്തുകയും ചെയ്യുക.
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

  // സിസ്റ്റം വാൾക്ലോക്കിനെ അടിസ്ഥാനമാക്കിയുള്ള ക്ലോക്ക് സൃഷ്ടിച്ച് അടിസ്ഥാന HlcTs മുന്നോട്ടുകൊണ്ടുപോകുക.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## ഇന്റർഫേസ് വിശദീകരണം

- `HlcTs`: ഭൗതിക മില്ലിസെക്കൻഡുകളും ലോജിക്കൽ കൗണ്ടറും ചേർന്ന ഹൈബ്രിഡ് ലോജിക്കൽ ടൈംസ്റ്റാമ്പ്; `tick`-ഉം `merge`-ഉം പിന്തുണയ്ക്കുന്നു.
- `WallClock`: Unix എപ്പോക്കിലെ മില്ലിസെക്കൻഡ് വാൾക്ലോക്ക് സ്രോതസ്സിന്റെ ട്രെയിറ്റ്; സിസ്റ്റം വാൾക്ലോക്കായ `SysWallClock`-ഉം ടെസ്റ്റിനുള്ള `MockWallClock`-ഉം ഉൾപ്പെടുന്നു.
- `HlcClock`: `max_drift_ms` ഡ്രിഫ്റ്റ് പരിശോധനയുള്ള ഒറ്റ-കോർ ഹൈബ്രിഡ് ലോജിക്കൽ ക്ലോക്ക്; `system`, `new`, `now`, `observe`, `last`, `max_drift_ms` എന്നിവ നൽകുന്നു.
- `DEFAULT_MAX_DRIFT_MS`: നോഡുകൾ തമ്മിലുള്ള ഭൗതിക ക്ലോക്ക് ഡ്രിഫ്റ്റിന് അനുവദിക്കുന്ന പരമാവധി മില്ലിസെക്കൻഡുകളുടെ ഡീഫോൾട്ട് മൂല്യം.
- `HlcErr`-ഉം `HlcResult`-ഉം: ഡ്രിഫ്റ്റ് പരിധി കവിയൽ, ലോജിക്കൽ കൗണ്ടർ ഓവർഫ്ലോ, അസാധുവായ ഡ്രിഫ്റ്റ് പരിധി തുടങ്ങിയ തെറ്റ് തരങ്ങളെ ഉൾക്കൊള്ളുന്നു.

## ആശ്രിതത്വങ്ങൾ

- [thiserror](https://crates.io/crates/thiserror)
