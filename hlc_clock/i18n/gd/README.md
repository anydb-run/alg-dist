# hlc_clock

Leabharlann chloc loidsigeach measgaichte monotonach le dearbhadh uachdair air drìft fiosaigeach.

Taobh a-staigh aon chridhe, solàthaichidh e gineadh stàmpaichean-ama gun ghlas a tha gu teann monotonach agus comas co-aonaidh adhbharach eadar nòdan. Nuair a bhi cloc balla an t-siostaim seasmhach no a' tilleadh air ais, cleachdaidh e cunntadair loidsigeach gus an òrdugh fho-sheòrsaidh a chumail a' dol air adhart, agus nuair a bhrisear crìoch drìft ro-suidhichte no nuair a thèid an cunntadair loidsigeach thar a chomais, diùltaidh e ùrachadh na staid ionadail.

## Eisimpleir cleachdaidh

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Cruthaich cloc loidsigeach measgaichte stèidhichte air cloc balla samhlachail.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Co-aonaich stàmpaichean-ama iomallach taobh a-staigh crìoch drìft, agus brosnach an cunntadair loidsigeach thar an fheadhainn iomallach.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Diùlt stàmpaichean-ama iomallach a tha nas motha na an crìoch drìft as àirde, agus cum an staid ionadail mar a tha i.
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

  // Cruthaich cloc stèidhichte air cloc balla an t-siostaim agus brosnach an HlcTs a tha fon chùl.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Mìneachadh eadar-aghaidh

- `HlcTs`: Stàmp-ama loidsigeach measgaichte air a dhèanamh suas de mhìleasan fiosaigeach agus cunntadair loidsigeach, a tha a' toirt taic do `tick` agus `merge`.
- `WallClock`: Feart tùs cloc balla mìleasan Unix Epoch; tha `SysWallClock` airson cloc balla an t-siostaim agus `MockWallClock` airson deuchainn air an togail a-steach.
- `HlcClock`: Cloc loidsigeach measgaichte aon-chridhe le dearbhadh drìft `max_drift_ms`, a' solàthar `system`, `new`, `now`, `observe`, `last` agus `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: Àireamh bhunaiteach de mhìleasan airson an drìft fiosaigeach as àirde a tha ceadaichte eadar nòdan.
- `HlcErr` agus `HlcResult`: Seòrsaichean mearachd a tha a' còmhdach drìft thar chomais, cunntadair loidsigeach thar a chomais, agus crìoch drìft neo-dhligheach.

## Eisimeileachdan

- [thiserror](https://crates.io/crates/thiserror)
