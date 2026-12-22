# hlc_clock

Bibliotek för monotona blandade logiska klockor med verifiering av övre gräns för fysisk drift.

Inom en enskild kärna tillhandahålls låslös, strikt monoton generering av tidsstämplar samt kausal sammanslagning mellan noder. När systemets väggklocka stannar eller backas upprätthålls en partiell ordning med ökande värden genom en logisk räknare, och om den fjärran fysiska tiden överskrider den förinställda driftterskeln eller den logiska räknaren överflödar, nekas uppdatering av det lokala tillståndet.

## Användningsexempel

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Skapa en blandad logisk klocka baserad på en simulerad väggklocka.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Slå samman fjärran tidsstämplar inom driftterskeln; den logiska räknaren fortskrider bortom den fjärran.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Neka fjärran tidsstämplar som överskrider den maximala driftterskeln; det lokala tillståndet förblir oförändrat.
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

  // Skapa en klocka baserad på systemets väggklocka och avancera den underliggande HlcTs.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Gränssnittsbeskrivning

- `HlcTs`: En blandad logisk tidsstämpel bestående av fysiska millisekunder och en logisk räknare, som stöder `tick` och `merge`.
- `WallClock`: Trait för väggklocka i Unix-epokens millisekunder; inkluderar den inbyggda systemväggklockan `SysWallClock` och testväggklockan `MockWallClock`.
- `HlcClock`: En monokärnig blandad logisk klocka med `max_drift_ms` för driftverifiering, som tillhandahåller `system`, `new`, `now`, `observe`, `last` och `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: Standardvärdet för den maximalt tillåtna fysiska klockdriften i millisekunder mellan noder.
- `HlcErr` och `HlcResult`: Feltyper som täcker överskriden drift, överflödande logisk räknare samt ogiltiga drifttersklar.

## Beroenden

- [thiserror](https://crates.io/crates/thiserror)
