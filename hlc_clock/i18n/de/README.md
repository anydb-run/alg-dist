# hlc_clock

Monotone gemischte Logikuhren-Bibliothek mit Überprüfung der Obergrenze für physikalische Drift.

Bietet innerhalb eines einzelnen Kerns sperrenfreie, streng monotone Zeitstempelgenerierung sowie kausale Zusammenführung über Knoten hinweg. Wenn die System-Wanduhr stehen bleibt oder zurückgedreht wird, bleibt die partielle Ordnung durch einen logischen Zähler aufrecht. Aktualisierungen des lokalen Zustands werden abgelehnt, wenn die physikalische Zeit eines entfernten Knotens den voreingestellten Driftschwellenwert überschreitet oder der logische Zähler überläuft.

## Anwendungsbeispiel

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Erstellen einer gemischten Logikuhr auf Basis einer simulierten Wanduhr.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Zusammenführen von entfernten Zeitstempeln innerhalb des Driftschwellenwerts; der logische Zähler wird über den entfernten Wert hinaus erhöht.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Ablehnen von entfernten Zeitstempeln, die den maximalen Driftschwellenwert überschreiten, wobei der lokale Zustand unverändert bleibt.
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

  // Erstellen einer Uhr auf Basis der System-Wanduhr und Vorantreiben des zugrunde liegenden HlcTs.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Schnittstellenbeschreibung

- `HlcTs`: Ein gemischter logischer Zeitstempel, bestehend aus physikalischen Millisekunden und einem logischen Zähler, unterstützt `tick` und `merge`.
- `WallClock`: Merkmal für eine Wanduhrquelle in Millisekunden ab dem Unix-Epoch; enthält die System-Wanduhr `SysWallClock` sowie die Test-Uhr `MockWallClock`.
- `HlcClock`: Eine monokernige gemischte Logikuhr mit Driftprüfung über `max_drift_ms`; stellt `system`, `new`, `now`, `observe`, `last` und `max_drift_ms` bereit.
- `DEFAULT_MAX_DRIFT_MS`: Standardmäßig zulässige maximale physikalische Uhrendrift zwischen Knoten in Millisekunden.
- `HlcErr` und `HlcResult`: Decken Fehlerarten wie Überschreiten des Driftschwellenwerts, Überlauf des logischen Zählers und ungültige Driftschwellenwerte ab.

## Abhängigkeiten

- [thiserror](https://crates.io/crates/thiserror)
