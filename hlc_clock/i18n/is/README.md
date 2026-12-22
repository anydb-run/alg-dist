# hlc_clock

Einhlið blönduð rökstímaklukkueining með yfirferðareftirliti fyrir eðlisfræðileg frávik.

Innan eins kjarna veitir hún læsilausa, stranglega einhliða stimplagerð og orsakasamruna milli hnúta. Þegar kerfisveggklokknan stöðvast eða fer aftur í tíma er rökrétt tæli notað til að viðhalda hlutlægri vexti, og uppfærsla staðbundins ástands er hafnað þegar fjarlægur eðlisfræðilegur tími fer yfir framfærð fráviksmörk eða rökrétt tælið yfirþreppir.

## Dæmi um notkun

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Búðu til blandaða rökstímaklukkuna sem byggir á hermdri veggklokkunni.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Sameinaðu fjarlæga stimpla innan fráviksmarka; rökrétt tælið þróast fram úr fjarlægum.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Hafnaðu fjarlæga stimplum sem fara yfir hámarksfráviksmörkin og staðbundið ástand óbreytt.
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

  // Búðu til klukkuna sem byggir á kerfisveggklokkunni og ýttu undir HlcTs í undirlagi.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Skýring á viðmóti

- `HlcTs`: Blandaður rökstímapunktur sem samanstendur af eðlisfræðilegum millisekúndum og rökréttu tæli; styður `tick` og `merge`.
- `WallClock`: Einkenni fyrir uppsprettu veggklocks í millisekúndum frá Unix-tímamótum; innbygdar eru kerfisveggklokkun `SysWallClock` og prófunarklokkuna `MockWallClock`.
- `HlcClock`: Blönduð rökstímaklukka fyrir eina kjarna með `max_drift_ms`-frávikseftirliti; býður upp á `system`, `new`, `now`, `observe`, `last` og `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: Sjálfgefið hámarksfrávik í millisekúndum milli eðlisfræðilegra klocka hnúta.
- `HlcErr` og `HlcResult`: Villutegundir sem ná yfir yfirgengileg frávik, yfirþrepp rökrétt tæli og ólögmæt fráviksmörk.

## Háðanir

- [thiserror](https://crates.io/crates/thiserror)
