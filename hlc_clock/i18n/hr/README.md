# hlc_clock

Monotona hibridna logička satnica s provjerom gornje granice fizičkog pomaka.

Na jednoj jezgri osigurava bezbravno, strogo monotono generiranje vremenskih oznaka te spajanje uzročnih relacija između čvorova. Kada se sustavni zidni sat zaustavi ili unatrag podesi, logički brojač održava rastući diookredni poredak, a ažuriranje lokalnog stanja odbija se kada udaljeno fizičko vrijeme premaši unaprijed postavljeni prag pomaka ili logički brojač doživi prelijevanje.

## Primjer uporabe

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Stvorite hibridnu logičku satnicu zasnovanu na simuliranom zidnom satu.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Spojite udaljene vremenske oznake koje su unutar praga pomaka te povećavajte logički brojač kako biste nadmašili udaljene vrijednosti.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Odbijte udaljene vremenske oznake koje premašuju maksimalni prag pomaka, a lokalno stanje ostane nepromijenjeno.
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

  // Stvorite satnicu zasnovanu na sustavnom zidnom satu i napredujte s temeljnim HlcTs-om.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Opis sučelja

- `HlcTs`: hibridna logička vremenska oznaka koja se sastoji od fizičkih milisekundi i logičkog brojača te podržava `tick` i `merge`.
- `WallClock`: značajka izvora zidnog sata u milisekundama od Unix epohe; uključuje sustavni zidni sat `SysWallClock` i testni `MockWallClock`.
- `HlcClock`: jednojezgrena hibridna logička satnica s provjerom pomaka `max_drift_ms`, koja pruža `system`, `new`, `now`, `observe`, `last` i `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: zadani maksimalni dopušteni fizički pomak između satova čvorova izražen u milisekundama.
- `HlcErr` i `HlcResult`: tipovi pogrešaka koji obuhvaćaju prekoračenje praga pomaka, prelijevanje logičkog brojača i nevaljane pragove pomaka.

## Ovisnosti

- [thiserror](https://crates.io/crates/thiserror)
