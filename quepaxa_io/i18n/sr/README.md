# quepaxa_io

QuePaxa механизам једнокружног консензуса за групу сведока без IO-драјвера.

Одвајањем мрежног и слоја за складиштење преко улаза догађаја и излаза радњи, предностни примарни чвор у одсуству сукоба потврђује слотове у једном кругу; при конкуренцији чворова или обнављању партиције аутоматски се враћа на вишекружну конвергенцију на основу насумичних приоритета, уз подршку за надокнаду срчаних пулсова и инсталацију компримованих снимака стања.

## Пример употребе

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Иницијализује стање реплика за сваки чвор групе сведока.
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

  // Предностни примарни чвор преко брзог једнокружног пута узастопно потврђује две команде.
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

  // Генерише компримовани снимак стања потврђених слотова и чисти историјске дневнике.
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

## Опис интерфејса

- `Replica`: реплика групе сведока без IO-а; преко `step` обрађује `Input` и враћа листу `Action`, а преко `compact_through` скраћује потврђене слотове.
- `ConsensusCfg` и `Snapshot`: параметри конфигурације групе сведока и структура описа снимка стања за надокнаду заосталих чворова.
- `Input` и `Action`: спољни улазни догађаји (мрежни омотач, тик логичког сата, локална предлога, инсталација снимка стања) и страни ефекти које треба извршити (слање пакета, потврђивање у реду, захтев за снимак стања).
- `Envelope` и `Msg`: поруке које чворови размењују — захтев за евидентирање, одговор на евидентирање, обавештење о одлуци, надокнада и срчани пулс.
- `SlotProposer`, `Register` и `Summary`: реализација стања за предлогу у једном слоту и бележник интервалних сажетака.
- `Slot`, `Step`, `ValueKey`, `Proposal` и `PriorityRng`: слотови дневника, логички бројеви корака, глобални идентификатори вредности, предлоге поређане по приоритету и детерминистички генератор насумичних бројева.
- `ConsensusErr` и `ConsensusResult`: дефиниције грешака — провера конфигурације, скуп чланова, горња граница оптерећења, застарели снимак стања и

## Зависности

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
