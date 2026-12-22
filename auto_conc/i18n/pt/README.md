# auto_conc

Agendador concorrente adaptativo para chamadas concorrentes multiinterface e multitoken, executado no runtime assíncrono mononúcleo [hio](https://docs.rs/hio).

O limiar real de rate limiting do serviço upstream frequentemente varia dinamicamente com o tempo e a cota da chave; um número fixo de concorrência ou desperdiça throughput, ou dispara rate limiting repetidamente.

`auto_conc` sonda o limite de concorrência de cada slot de forma independente, começando em `1`, ajusta suavemente a janela conforme a tendência da latência do primeiro byte e o resultado das respostas, e alterna e isola slots em caso de rate limiting ou invalidação permanente.

## Uso

O Linux tem `hio/uring` ativado por padrão. Após a aplicação ativar também `hio/epoll`, se o kernel ou o contêiner desativar o `io_uring`, em tempo de execução haverá fallback automático para `epoll`. Para usar apenas `epoll`, a aplicação deve desativar os recursos padrão desta biblioteca e do `hio` e ativar `hio/epoll`.

```rust
//! Demonstração de agendamento adaptativo de slot único: obter lease, reportar o tempo até o primeiro byte, tratar o resfriamento por rate limiting e ler o snapshot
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

  // Solicita o primeiro slot disponível com prioridade New
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // Relatar a duração do primeiro byte assim que os primeiros dados de resposta válidos forem recebidos
    lease.on_first_byte(Duration::from_millis(120));
    // Simula esse slot disparando rate limiting 429 e obtém a duração sugerida de resfriamento
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // Ao tentar novamente, ignora slots já resfriados e agenda imediatamente outro slot saudável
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

Executar exemplo:

```bash
cargo run -p auto_conc --example sim
```

## Interface

### Hub

Centro de agendamento de concorrência adaptativo para múltiplos slots.

- `Hub::new(slot_cnt, max_conc)`: cria o agendador com parâmetros padrão, número especificado de slots e limite global de concorrência
- `Hub::with_cfg(slot_cnt, cfg)`: cria o agendador usando um `Cfg` personalizado
- `acquire(prio, avoid)`: solicita um lease de slot disponível conforme a prioridade, ignora os slots em `avoid` e retorna `Acquire`
- `snap()`: retorna o snapshot agregado global `HubSnap` (concorrência atual, número de fluxos iniciados, janela atual e `cap`, pico histórico, número em fila, número de slots vivos e total acumulado de tokens)
- `slot_snap(slot)`: retorna o snapshot `SlotSnap` do slot especificado

### Cfg e DEFAULT_MAX

Configuração de parâmetros do agendador:

- `DEFAULT_MAX`: limite global de concorrência padrão `4096` (um slot individual ainda começa a sondagem em `1`)
- `max_conc`: limite total global de concorrência
- `probe_step`: intervalo mínimo de expansão da janela quando os dados estão confirmados e o estado é saudável (padrão: `1s`; ao definir como `0`, a expansão segue puramente o ritmo de chegada do primeiro byte)
- `base_cool` / `max_cool`: duração base e limite máximo do resfriamento por rate limiting (padrão `1s` a `30s`)
- `pace_gap`: intervalo mínimo entre envios consecutivos no mesmo slot (padrão `25ms`)

### Acquire e Lease

- `Acquire::Lease(lease)`: locação da slot adquirida; `slot()` retorna o índice da slot, `on_first_byte(ttft)` atualiza a linha de base de latência ao receber os primeiros dados de resposta e desbloqueia a expansão do fast start, `settle(outcome)` liquida a solicitação atual e retorna a indicação de cooldown
- `Acquire::Exhausted`: ainda há slots vivos, mas todos já estão cobertos por `avoid`
- `Acquire::AllDead`: todos os slots foram permanentemente desativados (ou o número de slots é `0`)

`Lease`, quando descartado antes de chamar `settle`, devolve automaticamente a cota como `Outcome::Abort`.

### Outcome

Feedback de encerramento da requisição:

- `Outcome::Ok { tok }`: requisição bem-sucedida e tokens acumulados
- `Outcome::Congest { severity, retry_after, tok }`: rate limiting, sobrecarga ou jitter de rede, dispara recuo da janela e resfriamento
- `Outcome::Abort`: cancelamento local ou falha não congestionada, apenas devolve o slot sem reduzir a janela
- `Outcome::Dead { code }`: falha permanente de autenticação ou cota (por exemplo, HTTP 401–403), isola permanentemente esse slot

### Prio, Phase e SlotSet

- `Prio`: prioridade estrita de três níveis para a fila de requisições, na ordem `Retry` (retentativa), `Cont` (continuação de múltiplas rodadas) e `New` (nova tarefa)
- `Phase`: Fase de congestão de slot, incluindo `Idle`, `Fast` (início rápido), `Probe`, `Cruise`, `Cool`, `Recover` e `Dead`
- `SlotSet`: bitmap compacto que registra os slots já tentados em uma única requisição; para `<= 64` slots, tudo fica inline, sem alocação no heap

## Mecanismo

- Fast start orientado por dados: cada slot, após emitir a primeira solicitação a partir de `Idle`, entra na fase `Fast`, partindo de `1` e mantendo no máximo `1` solicitação em trânsito sem dados válidos recebidos; somente ao receber os primeiros dados de resposta e com intervalo mínimo de `probe_step` (padrão: `1` segundo, configurável como `0`) desde a última expansão, incrementa `1` e libera a próxima conexão simultânea, até a primeira ocorrência de congestionamento ou erro
- Backoff ancorado em stream: na fase `Fast`, qualquer erro transitório ou congestionamento subsequente interrompe imediatamente o fast start e aplica backoff; erros concorrentes da mesma geração reduzem a janela apenas uma vez, com o piso ancorado no número de solicitações em stream que já receberam os primeiros dados de resposta, evitando uma avalanche de contrações sucessivas da janela
- Recuperação com sonda única: ao término do cooldown, entra na fase `Recover`, liberando apenas `1` solicitação não confirmada para verificar a recuperação do upstream; ao receber os primeiros dados de resposta, transita para `Cruise` e desbloqueia toda a janela
- Fila de três níveis O(1) e timer único: usa um slab de slots e um único despertador temporizado; ao cancelar ou descartar um Future por timeout, a remoção é O(1), sem vazamentos em segundo plano
