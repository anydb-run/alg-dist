# quepaxa_io

Без IO драйвер – механизъм за консенсус в един кръг за свидетелска група в QuePaxa.

Чрез разделяне на мрежовия и съхранителния слой посредством входни събития и изходни действия, предпочитаният главен възел изпраща слотовете в един кръг при липса на конфликти; при конкуренция между възли или възстановяване след разделяне автоматично преминава към многократни кръгове на сближаване с произволен приоритет и поддържа настигане чрез сърдечни удари и инсталиране на компресирани моменти.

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

  // Инициализира състоянието на репликите за всеки възел в свидетелската група.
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

  // Предпочитаният главен възел последователно изпраща две команди по бързия път в един кръг.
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

  // Генерира компресиран момент на изпратените слотове и изчиства историческите дневници.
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

## Описание на интерфейсите

- `Replica`: състояние на реплика в свидетелска група без IO, което обработва `Input` чрез `step` и връща списък от `Action`, както и отсича изпратените слотове чрез `compact_through`.
- `ConsensusCfg` и `Snapshot`: параметри на конфигурацията на свидетелската група и структура за описание на моменти, използвана за настигане от изоставащи възли.
- `Input` и `Action`: външни входни събития (мрежови обвивки, тикове на логическия часовник, местни предложения, инсталиране на моменти) и странични ефекти за изпълнение (изпращане на пакети, изпращане на ред, заявка за момент).
- `Envelope` и `Msg`: съобщения, разменяни между възли – заявки за запис, отговори на записи, известия за решение, настигане и сърдечни удари.
- `SlotProposer`, `Register` и `Summary`: реализация на състоянието за предложение в един слот и регистратор на обобщения за интервали.
- `Slot`, `Step`, `ValueKey`, `Proposal` и `PriorityRng`: слот в дневника, номер на логическа стъпка, глобален идентификатор на стойност, предложения, сортирани по приоритет, и детерминиран генератор на случайни числа.
- `ConsensusErr` и `ConsensusResult`: определения на грешки при валидиране на конфигурацията, състав на членовете, горна граница на товара, изтекъл момент и неизпратена компресия.

## Зависимости

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
