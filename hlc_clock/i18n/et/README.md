# hlc_clock

Hübriidloogiliste monotoonsete kellade raamatukogu, mis toetab füüsilise triivi ülempiiri kontrolli.

Pakub ühe tuuma piires lukustamata ja rangelt monotoonseid ajatempli genereerimise ning sõlmedevahelise kausaalse ühendamise võimalusi. Kui süsteemi seinakell peatub või taganeb, säilitab loogiline loendur osalise järjestuse kasvava korra ning lükkab tagasi kohaliku oleku uuendamise, kui kaugseadme füüsiline aeg ületab eelnevalt määratud triivi lävendi või loogiline loendur ülevoolab.

## Kasutusnäide

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Loo hübriidloogiline kell, mis põhineb simuleeritud seinakellal.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Ühenda kaugseadme ajatemplid, mis jäävad triivi lävendi piiresse, ning edenda loogilist loendurit, et see ületaks kaugseadme väärtust.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Tõrju kaugseadme ajatemplid, mis ületavad maksimaalse triivi lävendi, ning jäta kohalik olek muutumatuks.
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

  // Loo kell, mis põhineb süsteemi seinakellal, ja edenda aluskihi HlcTs-i.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Liidesed

- `HlcTs`: hübriidloogiline ajatempel, mis koosneb füüsilistest millisekunditest ja loogilisest loendurist ning toetab `tick`-i ja `merge`-i.
- `WallClock`: seinakella allika tunnus Unixi ajastu millisekundites; sisaldab sisseehitatud süsteemi seinakella `SysWallClock` ja testimiseks mõeldud `MockWallClock`-i.
- `HlcClock`: `max_drift_ms` drifti kontrolliga ühetuumaline hübriidloogiline kell, mis pakub funktsioone `system`, `new`, `now`, `observe`, `last` ja `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: vaikimisi lubatud maksimaalne sõlmede vaheline füüsiline kelladerevatsioon millisekundites.
- `HlcErr` ja `HlcResult`: hõlmavad veatüüpe nagu drifti ülempiiri ületamine, loogilise loenduri ülevool ja ebaseaduslik drifti lävi.

## Sõltuvused

- [thiserror](https://crates.io/crates/thiserror)
