# hlc_clock

Biblioteca de relógio lógico híbrido monotônico com verificação de limite superior de desvio físico.

Fornece, dentro de um único núcleo, geração de timestamps sem travas e estritamente monotônica, bem como fusão causal entre nós. Quando o relógio de parede do sistema fica estagnado ou retrocede, o contador lógico mantém a ordenação parcial crescente; recusa-se a atualizar o estado local quando o tempo físico remoto exceder o limite de desvio predefinido ou quando o contador lógico transbordar.

## Exemplo de uso

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Cria um relógio lógico híbrido baseado em um relógio de parede simulado.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Mescla timestamps remotos dentro do limite de desvio; o contador lógico avança para além do valor remoto.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Recusa timestamps remotos que excedem o limite máximo de desvio, mantendo o estado local inalterado.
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

  // Cria um relógio baseado no relógio de parede do sistema e avança o HlcTs subjacente.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Descrição da interface

- `HlcTs`: Timestamp lógico híbrido composto por milissegundos físicos e um contador lógico, com suporte a `tick` e `merge`.
- `WallClock`: Trait de fonte de relógio de parede em milissegundos desde a época Unix; inclui o relógio de parede do sistema `SysWallClock` e o de teste `MockWallClock`.
- `HlcClock`: Relógio lógico híbrido de núcleo único com verificação de desvio `max_drift_ms`; fornece `system`, `new`, `now`, `observe`, `last` e `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: Milissegundos de desvio máximo de relógio físico entre nós permitidos por padrão.
- `HlcErr` e `HlcResult`: Tipos de erro que abrangem desvio excedido, transbordamento do contador lógico e limites de desvio inválidos.

## Dependências

- [thiserror](https://crates.io/crates/thiserror)
