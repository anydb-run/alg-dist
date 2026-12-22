# hlc_clock

Monotons jauktās loģiskās laika pulkstenis ar fiziskās novirzes augšējās robežas pārbaudi.

Vienā kodolā nodrošina bloķēšanas bezloka, stingri monotonu laikatzīmju ģenerēšanu un cēloņsakarīgu apvienošanu starp mezgliem. Kad sistēmas sienas pulkstenis apstājas vai atgriežas atpakaļ, loģiskais skaitītājs uztur daļējās secības pieaugumu, un, ja attālais fiziskais laiks pārsniedz iepriekš iestatīto novirzes slieksni vai loģiskais skaitītājs pārpildās, vietējā stāvokļa atjaunināšana tiek atteikta.

## Lietošanas piemērs

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Izveidojiet jauktu loģisko pulksteni, kura pamatā ir simulēts sienas pulkstenis.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Apvienojiet attālo laikatzīmi novirzes sliekšņa robežās; loģiskais skaitītājs virzās tālāk par attālo.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Atteikt attālo laikatzīmi, kas pārsniedz maksimālo novirzes slieksni, un saglabāt vietējo stāvokli nemainīgu.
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

  // Izveidojiet pulksteni, kura pamatā ir sistēmas sienas pulkstenis, un virziet tā apakšējo HlcTs.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Saskarnes apraksts

- `HlcTs`: jaukta loģiskā laikatzīme, ko veido fiziskās milisekundes un loģiskais skaitītājs; atbalsta `tick` un `merge`.
- `WallClock`: Unix ēras milisekundžu sienas pulksteņa avota pazīme, iebūvēts sistēmas sienas pulkstenis `SysWallClock` un testēšanai paredzētais `MockWallClock`.
- `HlcClock`: viena kodola jauktais loģiskais pulkstenis ar `max_drift_ms` novirzes pārbaudi, nodrošina `system`, `new`, `now`, `observe`, `last` un `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: noklusējuma maksimālā pieļaujamā fizisko pulksteņu novirze starp mezgliem milisekundēs.
- `HlcErr` un `HlcResult`: kļūdu veidi, kas aptver novirzes pārsniegšanu, loģiskā skaitītāja pārpildīšanos un nelikumīgus novirzes sliekšņus.

## Atkarības

- [thiserror](https://crates.io/crates/thiserror)
