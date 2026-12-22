# hlc_clock

Een bibliotheek voor monotone hybride logische klokken met verificatie van de bovengrens voor fysieke drift.

Biedt binnen een enkele core lock-free, strikt monotone generatie van tijdstempels en de mogelijkheid om causale relaties tussen nodes samen te voegen. Wanneer de systeemwandklok stilstaat of wordt teruggedraaid, worden de partiële ordeningen via een logische teller in stijgende volgorde gehandhaafd. Updates van de lokale status worden geweigerd wanneer de fysieke tijd op een externe node de vooraf ingestelde driftdrempel overschrijdt of wanneer de logische teller overloopt.

## Gebruiksvoorbeeld

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Maak een hybride logische klok op basis van een gesimuleerde wandklok.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Voeg externe tijdstempels samen binnen de driftdrempel en laat de logische teller voorbij de externe teller gaan.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Weiger externe tijdstempels die de maximale driftdrempel overschrijden; de lokale status blijft ongewijzigd.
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

  // Maak een klok op basis van de systeemwandklok en update de onderliggende HlcTs.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Interfacebeschrijving

- `HlcTs`: Een hybride logische tijdstempel opgebouwd uit fysieke milliseconden en een logische teller, die `tick` en `merge` ondersteunt.
- `WallClock`: Een kenmerk voor de bron van een wandklok in milliseconden sinds het Unix-tijdperk. Bevat de ingebouwde systeemwandklok `SysWallClock` en de testklok `MockWallClock`.
- `HlcClock`: Een single-core hybride logische klok met `max_drift_ms`-driftverificatie, die `system`, `new`, `now`, `observe`, `last` en `max_drift_ms` aanbiedt.
- `DEFAULT_MAX_DRIFT_MS`: Het standaard maximaal toegestane aantal milliseconden fysieke klokdrift tussen nodes.
- `HlcErr` en `HlcResult`: Dekken fouttypes zoals het overschrijden van de driftdrempel, het overlopen van de logische teller en ongeldige driftdrempelwaarden.

## Afhankelijkheden

- [thiserror](https://crates.io/crates/thiserror)
