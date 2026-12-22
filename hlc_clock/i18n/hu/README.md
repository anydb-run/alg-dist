# hlc_clock

Monoton kevert logikai óra könyvtár fizikai eltolódás felső határának ellenőrzésével.

Egyetlen magon belül zárolásmentes, szigorúan monoton időbélyeg-generálást és csomópontok közötti kauzális egyesítést biztosít. Amikor a rendszer falórája leáll vagy visszatekerődik, a logikai számlálóra támaszkodva tartja fenn a részben rendezett növekedést, és ha a távoli fizikai idő meghaladja az előre beállított eltolódási küszöböt, vagy a logikai számláló túlcsordul, megtagadja a helyi állapot frissítését.

## Használati példa

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Szimulált falórára épülő kevert logikai óra létrehozása.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Az eltolódási küszöbön belüli távoli időbélyeg egyesítése, a logikai számláló a távoli érték fölé lép.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // A maximális eltolódási küszöböt meghaladó távoli időbélyeg elutasítása, a helyi állapot változatlan marad.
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

  // Rendszerfalórára épülő óra létrehozása és az alapul szolgáló HlcTs előreléptetése.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Felületi ismertető

- `HlcTs`: fizikai millimásodpercből és logikai számlálóból álló kevert logikai időbélyeg, amely támogatja a `tick` és a `merge` műveleteket.
- `WallClock`: az Unix-kor millimásodperces falórájának forrásjellemzője, beépítve a rendszerfalóra `SysWallClock` és a teszteléshez használt `MockWallClock`.
- `HlcClock`: `max_drift_ms` eltolódás-ellenőrzéssel rendelkező, egyetlen magon működő kevert logikai óra, amely a következőket biztosítja: `system`, `new`, `now`, `observe`, `last` és `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: a csomópontok közötti fizikai óraeltolódás alapértelmezés szerint megengedett maximális millimásodperces értéke.
- `HlcErr` és `HlcResult`: az eltolódás túllépését, a logikai számláló túlcsordulását és az érvénytelen eltolódási küszöböt lefedő hibatípusok.

## Függőségek

- [thiserror](https://crates.io/crates/thiserror)
