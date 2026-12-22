# quepaxa_io

Motor de consenso de una sola ronda para grupos de testigos QuePaxa sin controlador de E/S.

Desacopla las capas de red y almacenamiento mediante la entrada de eventos y la salida de acciones. El nodo primario preferente envía ranuras en una sola ronda cuando no hay conflictos; en caso de contienda entre nodos o recuperación de particiones, retrocede automáticamente a una convergencia de prioridad aleatoria en varias rondas. Además, admite la recuperación mediante latidos y la instalación de instantáneas comprimidas.

## Ejemplo de uso

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Inicializa la máquina de estados de réplica para cada nodo del grupo de testigos.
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

  // El nodo primario preferente envía dos comandos consecutivos a través de la ruta rápida de una sola ronda.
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

  // Genera una instantánea comprimida de las ranuras ya enviadas y limpia los registros históricos.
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

## Descripción de la interfaz

- `Replica`: máquina de estados de réplica para grupos de testigos sin E/S. Procesa `Input` mediante `step` y devuelve una lista de `Action`; recorta las ranuras ya enviadas mediante `compact_through`.
- `ConsensusCfg` y `Snapshot`: parámetros de configuración del grupo de testigos y estructura que describe la instantánea utilizada para la recuperación de nodos atrasados.
- `Input` y `Action`: eventos de entrada externos (envoltorios de red, ticks del reloj lógico, propuestas locales, instalación de instantáneas) y efectos secundarios pendientes de ejecución (envío de paquetes, envío ordenado, solicitud de instantáneas).
- `Envelope` y `Msg`: mensajes intercambiados entre nodos, como solicitudes de registro, respuestas de registro, notificaciones de resolución, recuperación y latidos.
- `SlotProposer`, `Register` y `Summary`: implementación de la máquina de estados para la propuesta de una ranura y del registrador de resúmenes de intervalos.
- `Slot`, `Step`, `ValueKey`, `Proposal` y `PriorityRng`: ranura de registro, número de paso lógico, identificador global de valor, propuesta ordenada por prioridad y generador de números aleatorios determinista.
- `ConsensusErr` y `ConsensusResult`: definiciones de errores relacionadas con la validación de la configuración, el conjunto de miembros, el límite de carga útil, las instantáneas caducadas y la compresión no enviada.

## Dependencias

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
