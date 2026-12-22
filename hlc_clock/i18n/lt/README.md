# hlc_clock

Monotoninė mišriųjų logikinių laikrodžių biblioteka, užtikrinanti fizikinio poslinkio viršutinės ribos patikrą.

Viename branduolyje ji suteikia be užraktų veikiančią, griežtai monotonišką žymų generavimo funkciją ir galimybę tarp mazgų sujungti priežastinius laikus. Kai sistemos sieninis laikrodis sustoja arba grįžta atgal, loginis skaitiklis išlaiko dalinės tvarkos didėjimą, o kai nuotolinis fizinis laikas viršija nustatytą poslinkio slenkstinę vertę arba loginis skaitiklis perpildomas, atmetamas vietinės būsenos atnaujinimas.

## Naudojimo pavyzdys

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Sukuriamas mišrusis loginis laikrodis, pagrįstas imituojamu sieniniu laikrodžiu.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Sujungiami nuotoliniai žymiai, esantys poslinkio slenkstinės vertės ribose, o loginis skaitiklis juda toliau už nuotolinį.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Atmetami nuotoliniai žymiai, viršijantys didžiausią poslinkio slenkstinę vertę, o vietinė būsena išlieka nepakitusi.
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

  // Sukuriamas laikrodis, pagrįstas sistemos sieniniu laikrodžiu, ir toliau judamas pagrindinis HlcTs.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Sąsajos aprašymas

- `HlcTs`: mišrioji loginio laiko žyma, sudaryta iš fizikinių milisekundžių ir loginio skaitiklio; palaiko `tick` ir `merge`.
- `WallClock`: Unix epochos milisekundžių sieninio laikrodžio šaltinio požymis; apima sistemos sieninį laikrodį `SysWallClock` ir testinį `MockWallClock`.
- `HlcClock`: vieno branduolio mišrusis loginis laikrodis su `max_drift_ms` poslinkio patikra; pateikia `system`, `new`, `now`, `observe`, `last` ir `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: numatytoji didžiausia mazgų fizikinių laikrodžių poslinkio vertė milisekundėmis.
- `HlcErr` ir `HlcResult`: apima tokius klaidų tipus kaip poslinkio viršijimas, loginio skaitiklio perpildymas ir netinkama poslinkio slenkstinė vertė.

## Priklausomybės

- [thiserror](https://crates.io/crates/thiserror)
