# hlc_clock

භෞතික විචලන ඉහළ සීමාව පරීක්ෂාව සහිත ඒකාකාර මිශ්‍ර තාර්කික කාල ඔරලෝසු පොතක.

එක් න්‍යෂ්ටියක් තුළ තාල්කු-රහිත, දැඩි ඒකාකාර කාලාංක නිර්මාණය සහ නෝඩ් අතුරින් හේතුමය සංයෝජන හැකියාව සපයයි. පද්ධති බිත්ති ඔරලෝසුව නතර වීම හෝ පසුබැස්වීමේදී, තාර්කික ගණකය මත රඳා ගෙන විෂම පිළිවෙළ උත්තරෝර්ධී තත්ත්වය පවත්වා ගනී; ඒමාදුරු භෞතික කාලය පෙරහැඳන් විචලන අවම සීමාව ඉක්මවීම හෝ තාර්කික ගණකය උපරිමයට ළඟා වීමේදී දේශීය තත්ත්වය යාවත්කාලීන කිරීම ප්‍රතික්ෂේප කරයි.

## භාවිත උදාහරණ

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // අනුකරණ බිත්ති ඔරලෝසුවක් මත පදනම් වූ මිශ්‍ර තාර්කික කාල ඔරලෝසුවක් නිර්මාණය කරයි.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // විචලන අවම සීමාව ඇතුළත දුරස්ථ කාලාංක සංයෝජනය කරයි; තාර්කික ගණකය දුරස්ථය ඉක්මවා ඉදිරියට ගෙන යයි.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // උපරිම විචලන අවම සීමාව ඉක්මවන දුරස්ථ කාලාංක ප්‍රතික්ෂේප කරයි; දේශීය තත්ත්වය වෙනස් නොවී පවතී.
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

  // පද්ධති බිත්ති ඔරලෝසුවක් මත පදනම් වූ කාල ඔරලෝසුවක් නිර්මාණය කර, යටිතල HlcTs ඉදිරියට ගෙන යයි.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## අතුරුමුහුණු විස්තර

- `HlcTs`: භෞතික මිලිතත්පර සහ තාර්කික ගණකයෙන් සමන්විත මිශ්‍ර තාර්කික කාලාංකයක්; `tick` සහ `merge` සඳහා සහාය දක්වයි.
- `WallClock`: Unix යුගයේ මිලිතත්පර බිත්ති ඔරලෝසු මූලාශ්‍ර ලක්ෂණයක්; අභ්‍යන්තර පද්ධති බිත්ති ඔරලෝසුව `SysWallClock` සහ පරීක්ෂණ සඳහා `MockWallClock` ඇතුළත් වේ.
- `HlcClock`: `max_drift_ms` විචලන පරීක්ෂාව සහිත එක් න්‍යෂ්ටි මිශ්‍ර තාර්කික කාල ඔරලෝසුවක්; `system`, `new`, `now`, `observe`, `last` සහ `max_drift_ms` සපයයි.
- `DEFAULT_MAX_DRIFT_MS`: නෝඩ් අතර භෞතික කාල ඔරලෝසු විචලනය සඳහා උපරිමව ඉවසන මිලිතත්පර ප්‍රමාණයේ ඉලක්කම් අගය.
- `HlcErr` සහ `HlcResult`: විචලන සීමාව ඉක්මවීම, තාර්කික ගණකය උපරිමයට ළඟා වීම සහ අවලංගු විචලන අවම සීමා වැනි දෝෂ වර්ග ආවරණය කරයි.

## යැපීම්

- [thiserror](https://crates.io/crates/thiserror)
