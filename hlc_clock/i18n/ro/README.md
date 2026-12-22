# hlc_clock

O bibliotecă de ceasuri logice hibride monotone, cu verificare a limitei superioare a derivelor fizice.

Pe un singur nucleu, oferă generare de marcaje temporale fără blocare, strict monotone, precum și fuzionarea cauzală între noduri. Când ceasul de perete al sistemului se oprește sau se dă înapoi, se bazează pe un contor logic pentru a menține o ordine parțială crescătoare; actualizarea stării locale este respinsă atunci când timpul fizic de la distanță depășește pragul de derivă presetat sau când contorul logic depășește capacitatea.

## Exemplu de utilizare

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Creează un ceas logic hibrid bazat pe un ceas de perete simulat.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Fuzionează marcajele temporale de la distanță aflate în limitele de derivă și avansează contorul logic dincolo de cel de la distanță.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Respinge marcajele temporale de la distanță care depășesc pragul maxim de derivă, menținând starea locală neschimbată.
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

  // Creează un ceas bazat pe ceasul de perete al sistemului și avansează HlcTs-ul subiacent.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Descrierea interfețelor

- `HlcTs`: un marcaj temporal logic hibrid format din milisecunde fizice și un contor logic, care suportă `tick` și `merge`.
- `WallClock`: o sursă de ceas de perete în milisecunde de la epoca Unix; include `SysWallClock` pentru ceasul de perete al sistemului și `MockWallClock` pentru teste.
- `HlcClock`: un ceas logic hibrid pe un singur nucleu, cu verificare a derivelor prin `max_drift_ms`, care oferă `system`, `new`, `now`, `observe`, `last` și `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: valoarea implicită a derivei maxime permise între ceasurile fizice ale nodurilor, exprimată în milisecunde.
- `HlcErr` și `HlcResult`: acoperă erori precum depășirea derivelor, depășirea contorului logic și valori ilegale ale pragului de derivă.

## Dependențe

- [thiserror](https://crates.io/crates/thiserror)
