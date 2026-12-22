# hlc_clock

Pirtûkxaneya saetên tevlihev ên mentiqî yên monoton bi kontrolkirina sînorê jorîn ê deviyasyona fizîkî.

Di hundirê yek navokê de, hilberandina morkirên demê yên bêqefl û bi monotoniya hişk, herwiha kapasîteya yekkirina sedemî ya di navbera girêkan de pêşkêş dike. Dema saeta dîwarî ya pergalê raweste an paşde were vegerandin, bi saya hejmarêrê mentiqî zêdebûna rêzika parçeyî diparêze; dema ku dema fizîkî ya dûr ji sînorê deviyasyonê yê pêşwext diyarkirî derbas bibe an hejmarêrê mentiqî tijî bibe, nûkirina rewşa herêmî red dike.

## Mînaka bikaranînê

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Saeteke tevlihev a mentiqî ya li ser saeta dîwarî ya simûlekirî ava bike.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Morkirên demê yên dûr ên di nav sînorê deviyasyonê de yek bike, hejmarêrê mentiqî ji ya dûr pêş bixe.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Morkirên demê yên dûr ên ku ji sînorê herî zêde yê deviyasyonê derbas dibin red bike, û rewşa herêmî bêguher bimîne.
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

  // Saeteke li ser saeta dîwarî ya pergalê ava bike û HlcTs-ya bingehîn pêş bixe.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Şîroveya navgînan

- `HlcTs`: Morkirê demê yê tevlihev yê mentiqî ku ji mîlîçirkeyên fizîkî û hejmarêrê mentiqî pêk tê; piştgirî dide `tick` û `merge`.
- `WallClock`: Taybetmendiya çavkaniya saeta dîwarî ya mîlîçirkeyên serdema Unixê; di hundirê xwe de saeta dîwarî ya pergalê ya `SysWallClock` û `MockWallClock` ya ceribandinê dihewîne.
- `HlcClock`: Saeteke tevlihev a mentiqî ya yek-navokî bi kontrolkirina deviyasyonê ya `max_drift_ms`; `system`, `new`, `now`, `observe`, `last` û `max_drift_ms` pêşkêş dike.
- `DEFAULT_MAX_DRIFT_MS`: Hejmara mîlîçirkeyan a herî zêde ya deviyasyona saeta fizîkî di navbera girêkan de ku bi awayê bingehîn tê destûrdayîn.
- `HlcErr` û `HlcResult`: Cureyên xeletiyên wek derbasbûna sînorê deviyasyonê, tijîbûna hejmarêrê mentiqî û sînorên deviyasyonê yên neqanûnî vedihewînin.

## Girêdayîbûn

- [thiserror](https://crates.io/crates/thiserror)
