# hlc_clock

Bibliothèque d'horloges logiques hybrides monotones dotée d'une vérification de la borne supérieure de dérive physique.

Au sein d'un même cœur, fournit la génération de timestamps sans verrou, strictement monotones, ainsi que la fusion causale inter-nœuds. Lorsque l'horloge murale du système s'arrête ou recule, les compteurs logiques maintiennent un ordre partiel croissant ; lorsque le temps physique distant dépasse le seuil de dérive prédéfini ou que le compteur logique déborde, la mise à jour de l'état local est refusée.

## Exemple d'utilisation

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Crée une horloge logique hybride basée sur une horloge murale simulée.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Fusionne les timestamps distants dont la dérive reste dans le seuil, le compteur logique avance au-delà de celui du distant.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Refuse les timestamps distants dépassant le seuil maximal de dérive, l'état local reste inchangé.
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

  // Crée une horloge basée sur l'horloge murale du système et fait progresser le HlcTs sous-jacent.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Description des interfaces

- `HlcTs` : Timestamp logique hybride composé de millisecondes physiques et d'un compteur logique, prenant en charge `tick` et `merge`.
- `WallClock` : Trait de source d'horloge murale en millisecondes depuis l'époque Unix, avec `SysWallClock` (horloge système) et `MockWallClock` (horloge de test) intégrés.
- `HlcClock` : Horloge logique hybride monocœur avec vérification de dérive `max_drift_ms`, offrant `system`, `new`, `now`, `observe`, `last` et `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS` : Nombre de millisecondes maximal de dérive d'horloge physique entre nœuds autorisé par défaut.
- `HlcErr` et `HlcResult` : Types d'erreurs couvrant le dépassement du seuil de dérive, le débordement du compteur logique et les seuils de dérive invalides.

## Dépendances

- [thiserror](https://crates.io/crates/thiserror)
