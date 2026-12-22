# quepaxa_io

Motor de consenso dunha soa rolda para grupos de testemuñas QuePaxa sen controlador de E/S.

Desacopla as capas de rede e almacenamento mediante entradas de eventos e saídas de accións; o nodo primario preferencial envía os espazos nunha soa rolda cando non hai conflitos e, en caso de competición entre nodos ou de recuperación dunha partición, retrocede automaticamente a unha converxencia de varias roldas con prioridades aleatorias, permitindo a recuperación mediante latidos e a instalación de instantáneas comprimidas.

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

  // Inicializa a máquina de estados das réplicas para cada nodo do grupo de testemuñas.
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

  // O nodo primario preferencial envía dous comandos consecutivos mediante a vía rápida dunha soa rolda.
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

  // Xera unha instantánea comprimida dos espazos xa confirmados e limpa os rexistros históricos.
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

## Descrición das interfaces

- `Replica`: máquina de estados dunha réplica dun grupo de testemuñas sen E/S, que procesa `Input` mediante `step` e devolve unha lista de `Action`, e que recorta os espazos xa confirmados mediante `compact_through`.
- `ConsensusCfg` e `Snapshot`: parámetros de configuración do grupo de testemuñas e estrutura de descrición de instantáneas empregada para que os nodos atrasados se recuperen.
- `Input` e `Action`: eventos de entrada externos (envelopes de rede, tics do reloxo lóxico, propostas locais e instalación de instantáneas) e efectos secundarios por executar (envío de paquetes, confirmación ordenada e solicitudes de instantáneas).
- `Envelope` e `Msg`: mensaxes intercambiadas entre nodos, incluídas solicitudes de rexistro, respostas de rexistro, notificacións de resolución, recuperación e latidos.
- `SlotProposer`, `Register` e `Summary`: implementación da máquina de estados de proposta dun espazo e do rexistrador de resumos por intervalos.
- `Slot`, `Step`, `ValueKey`, `Proposal` e `PriorityRng`: espazo do rexistro, número de paso lóxico, identificador global de valor, proposta ordenada por prioridade e xerador determinista de números aleatorios.
- `ConsensusErr` e `ConsensusResult`: definicións de erros relacionadas coa validación da configuración, o conxunto de membros, o límite de carga, as instantáneas caducadas e a compresión non confirmada.

## Dependencias

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
