# quepaxa_io

Mecanismo de consenso de uma única rodada para grupos de testemunhas QuePaxa, sem driver de E/S.

Desacopla as camadas de rede e armazenamento por meio de entrada de eventos e saída de ações. O nó primário preferencial submete slots em uma única rodada quando não há conflitos; em caso de competição entre nós ou recuperação de partição, reverte automaticamente para convergência de múltiplas rodadas com prioridades aleatórias, além de suportar recuperação por heartbeat e instalação de snapshot comprimido.

## Exemplo de uso

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Inicializa a máquina de estados de réplica para cada nó do grupo de testemunhas.
  for &id in &member_li {
    let cfg = ConsensusCfg {
      self_id: id,
      member_li: member_li.clone(),
      retransmit_tick: 2,
      heartbeat_tick: 4,
      max_payload_byte: 4096,
    };
    replica_map.insert(id, Replica::new(cfg)?);
  }

  let leader = NodeId(1);
  let mut queue: VecDeque<Envelope> = VecDeque::new();
  let mut commit_li: Vec<(NodeId, Slot, Vec<u8>)> = Vec::new();

  // O nó primário preferencial submete dois comandos consecutivos pelo caminho rápido de uma única rodada.
  for cmd in [b"set:alpha=1".as_slice(), b"set:beta=2".as_slice()] {
    if let Some(rep) = replica_map.get_mut(&leader) {
      for act in rep.step(Input::Propose {
        payload: cmd.to_vec(),
      })? {
        match act {
          Action::Send(env) => queue.push_back(env),
          Action::Commit { slot, payload, .. } => commit_li.push((leader, slot, payload)),
          Action::NeedSnapshot { .. } => {}
        }
      }
    }

    while let Some(env) = queue.pop_front() {
      let target = env.to;
      if let Some(rep) = replica_map.get_mut(&target) {
        for act in rep.step(Input::Msg(env))? {
          match act {
            Action::Send(next) => queue.push_back(next),
            Action::Commit { slot, payload, .. } => commit_li.push((target, slot, payload)),
            Action::NeedSnapshot { .. } => {}
          }
        }
      }
    }
  }

  // Gera um snapshot comprimido dos slots já submetidos e limpa o histórico de logs.
  if let Some(rep) = replica_map.get_mut(&leader) {
    let snap = rep.compact_through(Slot(1), b"state-v2".to_vec())?;
    println!(
      "leader fast_path={} committed={:?} snap_through={:?} total_commit={}",
      rep.fast_path_count(),
      rep.committed_slot(),
      snap.through_slot,
      commit_li.len()
    );
  }

  Ok(())
}
```

## Descrição da interface

- `Replica`: máquina de estados de réplica para grupos de testemunhas sem E/S; processa `Input` por meio de `step` e retorna uma lista de `Action`, além de truncar os slots já submetidos por meio de `compact_through`.
- `ConsensusCfg` e `Snapshot`: parâmetros de configuração do grupo de testemunhas e estrutura de descrição de snapshot para recuperação de nós desatualizados.
- `Input` e `Action`: eventos de entrada externos (envelopes de rede, ticks de relógio lógico, propostas locais, instalação de snapshot) e efeitos colaterais a serem executados (envio de pacotes, submissão sequencial, solicitação de snapshot).
- `Envelope` e `Msg`: mensagens trocadas entre nós, incluindo solicitações de registro, respostas de registro, notificações de decisão, mensagens de recuperação e heartbeats.
- `SlotProposer`, `Register` e `Summary`: implementação da máquina de estados de proposta de um único slot e do registrador de resumos de intervalo.
- `Slot`, `Step`, `ValueKey`, `Proposal` e `PriorityRng`: slot de log, número de passo lógico, identificador global de valor, propostas ordenadas por prioridade e gerador de números aleatórios determinístico.
- `ConsensusErr` e `ConsensusResult`: definições de erros relacionadas à validação de configuração, conjunto de membros, limite de carga útil, snapshots expirados e compressão não submetida.

## Dependências

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
