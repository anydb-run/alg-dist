# hlc_clock

Biblioteca de relojes lógicos híbridos monotónicos con verificación del límite superior de deriva física.

Proporciona, dentro de un único núcleo, la generación de marcas de tiempo sin bloqueos y estrictamente monotónicas, así como la capacidad de fusión causal entre nodos. Cuando el reloj del sistema se detiene o retrocede, se mantiene un orden parcial creciente mediante un contador lógico; además, se rechaza la actualización del estado local si el tiempo físico remoto supera el umbral de deriva preestablecido o si el contador lógico desborda.

## Ejemplos de uso

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Crea un reloj lógico híbrido basado en un reloj de pared simulado.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Fusiona marcas de tiempo remotas dentro del umbral de deriva y avanza el contador lógico por encima del remoto.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Rechaza marcas de tiempo remotas que superen el umbral máximo de deriva, manteniendo sin cambios el estado local.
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

  // Crea un reloj basado en el reloj de pared del sistema y avanza el HlcTs subyacente.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Descripción de las interfaces

- `HlcTs`: Marca de tiempo lógica híbrida compuesta por milisegundos físicos y un contador lógico; admite `tick` y `merge`.
- `WallClock`: Caracterización de la fuente de un reloj de pared de milisegundos basado en la época Unix; incluye el reloj de pared del sistema `SysWallClock` y el de pruebas `MockWallClock`.
- `HlcClock`: Reloj lógico híbrido de un solo núcleo con verificación de deriva mediante `max_drift_ms`; ofrece `system`, `new`, `now`, `observe`, `last` y `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: Número máximo predeterminado de milisegundos de deriva permitida entre los relojes físicos de los nodos.
- `HlcErr` y `HlcResult`: Tipos de error que abarcan el exceso de deriva, el desbordamiento del contador lógico y los umbrales de deriva inválidos, entre otros.

## Dependencias

- [thiserror](https://crates.io/crates/thiserror)
