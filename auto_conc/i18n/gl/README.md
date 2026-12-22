# auto_conc

Agendador de concorrencia adaptativo para chamadas concurrentes de múltiples interfaces e múltiples tokens, executado sobre o tempo de execución asíncrono de un só núcleo [hio](https://docs.rs/hio).

Os limiares reais de limitación de taxa dos servizos upstream adoitan variar co tempo e coa cota das claves; un número fixo de concorrencia ou ben desaproveita o rendemento ou ben provoca limitacións de taxa repetidas.

`auto_conc` sondea de forma independente o límite de concorrencia de cada ranura partindo de `1`, axusta suavemente a xanela segundo a tendencia da latencia ao primeiro byte e o resultado das respostas, e cambia e illa ranuras cando se produce limitación de taxa ou invalidación permanente.

## Uso

Linux activa por defecto `hio/uring`. Cando unha aplicación tamén activa `hio/epoll`, se o kernel ou o contenedor desactiva `io_uring`, durante a execución volverá automaticamente a `epoll`. Cando só se use `epoll`, a aplicación deberá desactivar as funcionalidades predeterminadas desta biblioteca e de `hio`, e activar `hio/epoll`.

```rust
//! Demostración de despacho adaptativo dunha soa ranura: obter unha concesión, informar do tempo ata o primeiro byte, xestionar o arrefriamento por limitación de taxa e ler a instantánea
//!
//! cargo run -p auto_conc --example sim

use std::{num::NonZeroU16, time::Duration};

use auto_conc::{Acquire, Cfg, Hub, Outcome, Prio, SlotSet};

#[hio::main]
async fn main() {
  let hub = Hub::with_cfg(
    2,
    Cfg {
      max_conc: NonZeroU16::new(64).unwrap(),
      ..Cfg::default()
    },
  );
  let mut avoid = SlotSet::new(2);

  // Solicitar a primeira ranura dispoñible coa prioridade New
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Reportar o tempo do primeiro byte cando se reciban os primeiros datos de resposta válidos
    lease.on_first_byte(Duration::from_millis(120));
    // Simular que esta ranura activa a limitación de taxa 429 e obter a duración suxerida de arrefriamento
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // Ao reintentar, omitir as ranuras xa arrefriadas e despachar de inmediato a outra ranura sa
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::Retry, &avoid).await {
    let slot = lease.slot();
    lease.on_first_byte(Duration::from_millis(90));
    lease.settle(Outcome::Ok { tok: 420 });
    println!("retry succeeded on slot {slot}");
  }

  let snap = hub.snap();
  println!("peak={} cap={} tok={}", snap.peak, snap.cap, snap.tok);
}
```

Executar o exemplo:

```bash
cargo run -p auto_conc --example sim
```

## Interface

### Hub

Centro de despacho de concorrencia adaptativa con múltiples ranuras.

- `Hub::new(slot_cnt, max_conc)`: crea o planificador cos parámetros predeterminados, o número de ranuras indicado e o límite global de concorrencia
- `Hub::with_cfg(slot_cnt, cfg)`: crea o planificador cun `Cfg` personalizado
- `acquire(prio, avoid)`: solicita unha concesión de ranura dispoñible segundo a prioridade, omitindo as ranuras de `avoid`, e devolve `Acquire`
- `snap()`: devolve a instantánea resumida global `HubSnap` (concorrencia actual, número de fluxos xa iniciados, xanela actual e `cap`, pico histórico, número en cola, número de ranuras vivas, total de tokens)
- `slot_snap(slot)`: devolve a instantánea `SlotSnap` da ranura indicada

### Cfg e DEFAULT_MAX

Configuración dos parámetros do planificador:

- `DEFAULT_MAX`: límite global de concorrencia predeterminado `4096` (cada ranura segue a comezar a sondaxe desde `1`)
- `max_conc`: límite total global de concorrencia
- `probe_step`: intervalo mínimo de expansión da xanela cando os datos están confirmados e saudables (por defecto `1s`; se se pon en `0`, a expansión segue puramente o ritmo da chegada do primeiro byte)
- `base_cool` / `max_cool`: duración básica e máxima do arrefriamento por limitación de taxa (predeterminado de `1s` a `30s`)
- `pace_gap`: intervalo mínimo entre envíos consecutivos na mesma ranura (predeterminado `25ms`)

### Acquire e Lease

- `Acquire::Lease(lease)`: a cesión de fenda obtida; `slot()` devolve o índice da fenda, `on_first_byte(ttft)` actualiza a liña base de latencia e desbloquea a expansión de arranque rápido ao recibir a primeira data de resposta, `settle(outcome)` liquida esta solicitude e devolve unha indicación de resfriamento
- `Acquire::Exhausted`: aínda hai ranuras vivas, pero todas están cubertas por `avoid`
- `Acquire::AllDead`: todas as ranuras están desactivadas permanentemente (ou o número de ranuras é `0`)

Se se descarta un `Lease` antes de chamar a `settle`, devólvese automaticamente a cota como `Outcome::Abort`.

### Outcome

Retroalimentación de liquidación da solicitude:

- `Outcome::Ok { tok }`: a solicitude tivo éxito e acumula o número de tokens
- `Outcome::Congest { severity, retry_after, tok }`: limitación de taxa, sobrecarga ou axitación da rede, que activa o retroceso da xanela e o arrefriamento
- `Outcome::Abort`: cancelación local ou fallo non por conxestión; só devolve a ranura sen reducir a xanela
- `Outcome::Dead { code }`: autenticación ou cota invalidada permanentemente (por exemplo, HTTP 401–403); illa permanentemente a ranura

### Prio, Phase e SlotSet

- `Prio`: tres niveis de prioridade estrita na cola de solicitudes, en orde: `Retry` (reintento), `Cont` (continuación de varias roldas) e `New` (nova tarefa)
- `Phase`: fase de conxestión do slot, inclúe `Idle`, `Fast` (arranque rápido), `Probe`, `Cruise`, `Cool`, `Recover` e `Dead`
- `SlotSet`: mapa de bits compacto que rexistra as ranuras xa intentadas nunha solicitude; con `<= 64` ranuras todo se almacena en liña, sen asignación no heap

## Mecanismo

- Arranque rápido dirixido por datos: cada fenda entra na fase `Fast` despois de emitir a primeira solicitude desde `Idle`, partindo de `1` e conservando no máximo `1` solicitude en curso sen datos válidos; só se engade `1` e se permite a seguinte concorrencia cando se reciba a primeira data de resposta e transcorra polo menos `probe_step` (por defecto `1` segundo, pode pórse en `0`) desde a última expansión, ata que aparezca a primeira congestión ou erro
- Retroteo ancorado na corrente: calquera erro transitorio na fase `Fast` ou congestión posterior remata o arranque rápido de inmediato e aplicase o retroteo; os erros de concorrencia na mesma xeración só reducen a xanela unha vez, co mínimo ancorado no número de solicitudes en curso que xa recibiron a primeira data de resposta, evitando unha avalancha de reducións en cascada
- Recuperación con sonda única: despois do resfriamento, entrase na fase `Recover`, permitindo só `1` solicitude non confirmada para verificar a recuperación do upstream; cando se reciba a primeira data de resposta, transítase a `Cruise` desbloqueando a xanela completa
- Colas O(1) de tres niveis e un único temporizador: empréganse un slab de ranuras e un único espertador de temporizador; cando unha tarefa se cancela ou se descarta o Future por tempo de espera, a eliminación é O(1), sen fugas en segundo plano
