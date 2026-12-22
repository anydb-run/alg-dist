# hlc_clock

Monotoninen sekoitettu logiikkakellotuskirjasto, jossa on fysikaalisen kelloerohdustuksen ylärajan tarkistus.

Tarjoaa yhdellä ydinprosessorilla lukituksettomaa ja tiukasti monotonista aikaleimojen luontia sekä solmujen välisten syy-seuraussuhteiden yhdistämistä. Kun järjestelmän seinäkello pysähtyy tai palaa taaksepäin, logiikkalaskuri ylläpitää osittaisjärjestyksen kasvua. Kun etäisen solmun fysikaalinen aika ylittää ennalta määritetyn kelloerohdyskynnysarvon tai logiikkalaskuri ylittää kapasiteettinsa, paikallisen tilan päivitys estetään.

## Käyttöesimerkki

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Luo sekoitettu logiikkakello simuloidun seinäkellon pohjalta.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Yhdistä etäisten solmujen aikaleimat kelloerohdyskynnysarvon sisällä ja etene logiikkalaskurilla etäisen solmun ajantasaa pidemmälle.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Hylkää etäisten solmujen aikaleimat, jotka ylittävät enimmäiselle kelloerohdyskynnysarvolle, ja säilytä paikallinen tila ennallaan.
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

  // Luo järjestelmän seinäkelloon perustuva kello ja edistä perustason HlcTs.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Rajapintaseloste

- `HlcTs`: Fysikaalisista millisekunneista ja logiikkalaskurista koostuva sekoitettu logiikka-aikaleima, joka tukee `tick`- ja `merge`-toimintoja.
- `WallClock`: Unix-ajanlaskun alkupisteeseen perustuva millisekuntien seinäkellolähdeominaisuus, joka sisältää järjestelmän seinäkellon `SysWallClock` ja testikäyttöön tarkoitetun `MockWallClock`.
- `HlcClock`: Yhdellä ydinprosessorilla toimiva sekoitettu logiikkakello, jossa on `max_drift_ms`-kelloerohdustarkistus. Tarjoaa `system`, `new`, `now`, `observe`, `last` ja `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: Oletusarvoinen suurin sallittu solmujen välinen fysikaalinen kelloerohdus millisekunteina.
- `HlcErr` ja `HlcResult`: Virhetyypit, jotka kattavat kelloerohduksen ylitykset, logiikkalaskurin ylitykset sekä virheelliset kelloerohdyskynnysarvot.

## Riippuvuudet

- [thiserror](https://crates.io/crates/thiserror)
