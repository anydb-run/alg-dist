# hlc_clock

Drift fisikoaren goi-muga egiaztatzen duen logika mistoko ordu-erloju monotonoko liburutegia.

Muin bakarrean, blokeorik gabeko eta zorrotz monotonoko zigilu temporalak sortzeko eta nodoen arteko kausazko bateratzea egiteko gaitasuna eskaintzen du. Sistemako horma-erlojua gelditzen edo atzera egiten duenean, kontagailu logikoari esker mantentzen da ordena partzialaren gorakada; eta urruneko denbora fisikoak aurrez zehaztutako drift-atalasea gainditzen duenean edo kontagailu logikoak gainezka egiten duenean, tokiko egoera eguneratzeari uko egiten dio.

## Erabilera-adibidea

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Sortu horma-erloju simulatu batean oinarritutako logika mistoko ordu-erlojua.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Bateratu drift-atalasearen barruan dauden urruneko zigilu temporalak; kontagailu logikoak aurrera eginez urrunekoa gainditzen du.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Ukatu gehieneko drift-atalasea gainditzen duten urruneko zigilu temporalak, eta tokiko egoera aldatu gabe mantendu.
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

  // Sortu sistemako horma-erlojuan oinarritutako ordu-erlojua eta aurrera eraman azpiko HlcTs.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Interfazearen azalpena

- `HlcTs`: milisegundo fisikoek eta kontagailu logikoak osatutako logika mistoko zigilu temporala; `tick` eta `merge` onartzen ditu.
- `WallClock`: Unix garaiaren milisegundotan neurtutako horma-erloju iturriaren ezaugarria; barnean sistema-horma-erlojua `SysWallClock` eta probetarako `MockWallClock` ditu.
- `HlcClock`: `max_drift_ms` drift-egiaztapena duen muin bakarreko logika mistoko ordu-erlojua; `system`, `new`, `now`, `observe`, `last` eta `max_drift_ms` eskaintzen ditu.
- `DEFAULT_MAX_DRIFT_MS`: nodoen arteko erloju fisikoen drift-aren gehieneko baimendutako balioa milisegundotan, lehenetsia.
- `HlcErr` eta `HlcResult`: drift-muga gainditzea, kontagailu logikoaren gainezka egitea eta drift-atalase baliogabea bezalako errore-motak biltzen dituzte.

## Mendekotasunak

- [thiserror](https://crates.io/crates/thiserror)
