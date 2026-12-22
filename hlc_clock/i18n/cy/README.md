# hlc_clock

Llyfrgell gloc rhynghyfrydol monotonig sy'n cynnwys gwiriad ar y terfyn uchaf o ddrifft ffisegol.

Mewn un craidd, mae'n darparu cynhyrchu stampiau amser heb glo ac yn ddilynol yn llym, ynghyd â gallu uno achosiol rhwng nodau. Pan fydd cloc waliau'r system yn sefyll neu'n mynd yn ôl, mae'n dibynnu ar gyfrifwr rhesymegol i gynnal cynnydd mewn trefn rhannol; ac pan fydd amser ffisegol pell yn fwy na'r trothwy drifft rhagosodedig neu pan fydd y cyfrifwr rhesymegol yn gorlifo, mae'n gwrthod diweddaru'r cyflwr lleol.

## Enghraifft o ddefnydd

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Creu cloc rhynghyfrydol sy'n seiliedig ar gloc waliau ffug.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Uno stampiau amser pell o fewn y trothwy drifft; mae'r cyfrifwr rhesymegol yn cynyddu y tu hwnt i'r gellwedd.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Gwrthod stampiau amser pell sy'n fwy na'r trothwy drifft fwyaf; mae'r cyflwr lleol yn aros heb newid.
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

  // Creu cloc sy'n seiliedig ar gloc waliau'r system a chynyddu'r HlcTs isod.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Dogfen o'r rhyngwyneb

- `HlcTs`: Stamp amser rhynghyfrydol sy'n cynnwys milieiliadau ffisegol a chyfrifwr rhesymegol, sy'n cefnogi `tick` a `merge`.
- `WallClock`: Nodweddion ffynhonnell cloc waliau milieiliadau Unix; mae'n cynnwys `SysWallClock` (cloc waliau'r system) a `MockWallClock` (cloc waliau ffug ar gyfer profion).
- `HlcClock`: Cloc rhynghyfrydol un craidd â gwiriad drifft `max_drift_ms`, sy'n darparu `system`, `new`, `now`, `observe`, `last` a `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: Y nifer fwyaf arferol o milieiliadau a ganiateir ar gyfer drifft ffisegol rhwng nodau.
- `HlcErr` a `HlcResult`: Mathau o gamgymeriadau sy'n cwmpasu drifft gormodol, gorlif cyfrifwr rhesymegol a throthwy drifft anghyfreithlon.

## Dibyniaethau

- [thiserror](https://crates.io/crates/thiserror)
