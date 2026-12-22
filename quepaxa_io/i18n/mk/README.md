# quepaxa_io

QuePaxa механизам за консензус во еден круг за група на сведоци без IO-драјвери.

Преку влез на настани и излез на дејства се одвојуваат мрежниот слој и слојот за складирање. Претпочитаниот главен јазол ги потврдува слотовите во еден круг кога нема судири, а при конкуренција меѓу јазлите или при обновување на поделба автоматски се враќа на повеќекружно конвергирање со случајни приоритети; исто така поддржува догонување преку сигнали за активност и инсталирање со компресија на снимки.

## Пример за употреба

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Иницијализирајте ја состојбената машина на реплика за секој јазол во групата на сведоци.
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

  // Претпочитаниот главен јазол последователно потврдува две команди преку брз патеката во еден круг.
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

  // Генерирајте компресирана снимка на потврдените слотови и исчистете ги историските дневници.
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

## Опис на интерфејсот

- `Replica`: состојбена машина на реплика за група на сведоци без IO, која преку `step` обработува `Input` и враќа список од `Action`, а преку `compact_through` ги скратува потврдените слотови.
- `ConsensusCfg` и `Snapshot`: параметри за конфигурација на групата на сведоци и структура со опис на снимката што се користи за догонување на заостанатите јазли.
- `Input` и `Action`: надворешни настани за влез (мрежни обвивки, тикови на логичкиот часовник, локални предлози и инсталирање снимки) и дејства за извршување (испратување пораки, последователно потврдување и барање снимки).
- `Envelope` и `Msg`: пораки што се разменуваат меѓу јазлите, вклучувајќи записани барања, потврди за записи, известувања за одлуки, догонување и сигнали за активност.
- `SlotProposer`, `Register` и `Summary`: состојбена машина за предлози во еден слот и реализација на бележник за интервални резимеа.
- `Slot`, `Step`, `ValueKey`, `Proposal` и `PriorityRng`: слот во дневникот, број на логичкиот чекор, глобален идентификатор на вредноста, предлози сортирани според приоритет и детерминистички генератор на случајни броеви.
- `ConsensusErr` и `ConsensusResult`: дефиниции на грешки за проверка на конфигурацијата, состав на членовите, горна граница на товарот, истечени снимки и непотврдена компресија.

## Зависности

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
