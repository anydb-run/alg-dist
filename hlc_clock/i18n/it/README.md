# hlc_clock

Libreria di orologi logici ibridi monotoni con verifica del limite massimo di deriva fisica.

All'interno di un singolo core, fornisce generazione di timestamp senza lock, strettamente monotoni, e capacità di fusione causale tra nodi. Quando l'orologio di sistema si ferma o viene riportato indietro, si affida al contatore logico per mantenere un ordinamento parziale crescente; inoltre, rifiuta l'aggiornamento dello stato locale qualora il tempo fisico remoto superi la soglia di deriva predefinita o il contatore logico vada in overflow.

## Esempio di utilizzo

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Crea un orologio logico ibrido basato su un orologio di sistema simulato.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Unisce i timestamp remoti entro la soglia di deriva, incrementando il contatore logico al di sopra di quelli remoti.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Rifiuta i timestamp remoti che superano la soglia massima di deriva, mantenendo invariato lo stato locale.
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

  // Crea un orologio basato sull'orologio di sistema e avanza l'HlcTs sottostante.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Descrizione delle interfacce

- `HlcTs`: timestamp logico ibrido composto da millisecondi fisici e un contatore logico, supporta `tick` e `merge`.
- `WallClock`: interfaccia per la fonte di un orologio di sistema in millisecondi dall'epoca Unix; include `SysWallClock` (orologio di sistema integrato) e `MockWallClock` (per i test).
- `HlcClock`: orologio logico ibrido single-core con verifica della deriva tramite `max_drift_ms`; fornisce `system`, `new`, `now`, `observe`, `last` e `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: valore predefinito del drift massimo consentito tra gli orologi fisici dei nodi, espresso in millisecondi.
- `HlcErr` e `HlcResult`: tipi di errore che coprono superamento della soglia di deriva, overflow del contatore logico e soglie di deriva non valide.

## Dipendenze

- [thiserror](https://crates.io/crates/thiserror)
