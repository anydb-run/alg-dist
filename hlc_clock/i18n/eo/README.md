# hlc_clock

Monotona miksita logika horloĝa biblioteko kun kontrolado de la supra limo de fizika drivo.

En unu kerno ĝi provizas senŝlosilan, strikte monotonan generadon de tempomarkoj kaj kapablon de transnoda kaŭza kunfandado. Kiam la sistema mura horloĝo haltas aŭ retroiras, ĝi fidas je logika nombrilo por konservi la partan ordon kreskanta, kaj ĝi rifuzas ĝisdatigi la lokan staton kiam la fora fizika tempo superas la antaŭdifinitan drivan sojlon aŭ kiam la logika nombrilo superfluas.

## Ekzemplo de uzado

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Kreu miksitan logikan horloĝon bazitan sur simula mura horloĝo.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Kunfandu forajn tempomarkojn ene de la driva sojlo, kaj la logika nombrilo antaŭeniĝas preter la fora.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Rifuzu forajn tempomarkojn superantajn la maksimuman drivan sojlon, kaj konservu la lokan staton senŝanĝa.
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

  // Kreu horloĝon bazitan sur la sistema mura horloĝo kaj antaŭenigu la suban HlcTs.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Interfaca priskribo

- `HlcTs`: Miksita logika tempomarko konsistanta el fizikaj milisekundoj kaj logika nombrilo, kiu subtenas `tick` kaj `merge`.
- `WallClock`: Trajto de fonto por mura horloĝo en milisekundoj ekde la Unix-epoko; ĝi enhavas la sisteman murhorloĝon `SysWallClock` kaj la testan `MockWallClock`.
- `HlcClock`: Unukerna miksita logika horloĝo kun `max_drift_ms`-driva kontrolado, kiu provizas `system`, `new`, `now`, `observe`, `last` kaj `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: Defaŭlta permesata maksimuma nombro de milisekundoj por fizika horloĝa drivo inter nodoj.
- `HlcErr` kaj `HlcResult`: Erartipoj kovrantaj troan drivon, superfluecon de la logika nombrilo, kontraŭleĝan drivan sojlon kaj aliajn erarojn.

## Dependoj

- [thiserror](https://crates.io/crates/thiserror)
