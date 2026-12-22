# hlc_clock

Biblioteca de reloxos lóxicos mixtos monótonos con verificación do límite superior de desvío físico.

Proporciona, dentro dun único núcleo, xeración de selos temporais estritamente monótona e sen bloqueos, así como fusión causal entre nós. Cando o reloxo do sistema se detén ou retrocede, mantén o incremento da orde parcial mediante un contador lóxico; ademais, rexeita a actualización do estado local cando o tempo físico remoto supera o limiar de desvío predefinido ou o contador lóxico desborda.

## Exemplo de uso

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Crea un reloxo lóxico mixto baseado nun reloxo de parede simulado.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Fusiona os selos temporais remotos dentro do limiar de desvío, o contador lóxico avanza por riba do remoto.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Rexeita os selos temporais remotos que superan o limiar máximo de desvío, e o estado local permanece inalterado.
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

  // Crea un reloxo baseado no reloxo de parede do sistema e avanza o HlcTs subxacente.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Descrición das interfaces

- `HlcTs`: selo temporal lóxico mixto composto por milisegundos físicos e un contador lóxico, compatible con `tick` e `merge`.
- `WallClock`: característica de orixe dun reloxo de parede en milisegundos desde a época Unix; inclúe o reloxo de parede do sistema `SysWallClock` e o `MockWallClock` para probas.
- `HlcClock`: reloxo lóxico mixto de núcleo único con verificación de desvío mediante `max_drift_ms`; ofrece `system`, `new`, `now`, `observe`, `last` e `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: número predeterminado máximo de milisegundos de desvío permitido entre os reloxos físicos dos nós.
- `HlcErr` e `HlcResult`: tipos de erro que abranguen o desvío excedido, o desbordamento do contador lóxico e os limiares de desvío inválidos.

## Dependencias

- [thiserror](https://crates.io/crates/thiserror)
