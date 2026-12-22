# quepaxa_io

Однораундовый консенсус-движок QuePaxa для свидетельной группы без IO-драйвера.

Сетевой уровень и уровень хранения разделены через входные события и выходные действия: предпочитаемый главный узел при отсутствии конфликтов фиксирует слот за один раунд, а при конкуренции узлов или восстановлении после разделения сети автоматически переходит к многораундовой сходимости со случайными приоритетами; также поддерживаются догон по heartbeat и установка сжатых снимков.

## Пример использования

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Инициализация машины состояний реплики для каждого узла свидетельной группы.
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

  // Предпочитаемый главный узел через однораундовый быстрый путь последовательно фиксирует две команды.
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

  // Формирование сжатого снимка зафиксированных слотов и очистка исторических журналов.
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

## Описание интерфейсов

- `Replica`: машина состояний реплики свидетельной группы без IO; обрабатывает `Input` через `step` и возвращает список `Action`, а также усекает зафиксированные слоты через `compact_through`.
- `ConsensusCfg` и `Snapshot`: параметры конфигурации свидетельной группы и структура описания снимка для догона отстающих узлов.
- `Input` и `Action`: внешние входные события (сетевые конверты, тики логических часов, локальные предложения, установка снимков) и побочные эффекты для выполнения (отправка пакетов, упорядоченная фиксация, запрос снимков).
- `Envelope` и `Msg`: сообщения, которыми обмениваются узлы: запросы записи, ответы на запись, уведомления о решениях, догон и heartbeat.
- `SlotProposer`, `Register` и `Summary`: реализация машины состояний предложения одного слота и регистратора сводок по интервалам.
- `Slot`, `Step`, `ValueKey`, `Proposal` и `PriorityRng`: слоты журнала, номера логических шагов, глобальные идентификаторы значений, предложения, упорядоченные по приоритету, и детерминированный генератор случайных чисел.
- `ConsensusErr` и `ConsensusResult`: определения ошибок, включая проверку конфигурации, состав участников, ограничение полезной нагрузки, устаревшие снимки и сжатие незафиксированных данных.

## Зависимости

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
