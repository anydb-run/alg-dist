# quepaxa_io

Однораундовий консенсусний механізм QuePaxa для групи свідків без IO-драйверів.

Через роздільне оброблення подій на вході та дій на виході мережевий і сховищний шари роз’єднані; вузол-кандидат у провідні за відсутності конфліктів фіксує слот за один раунд, а під час конкуренції між вузлами чи відновлення після розколу автоматично переходить до багаторундової збіжності за випадковим пріоритетом, підтримуючи також доглядання за серцебиттями та встановлення стиснутих знімків.

## Приклад використання

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Ініціалізувати автомати станів реплік для кожного вузла групи свідків.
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

  // Вузол-кандидат у провідні через однораундовий швидкий шлях послідовно фіксує дві команди.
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

  // Створити стиснений знімок зафіксованих слотів і очистити історичний журнал.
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

## Опис інтерфейсів

- `Replica`: автомат станів репліки групи свідків без IO; через `step` обробляє `Input` і повертає список `Action`, а через `compact_through` відтинає зафіксовані слоти.
- `ConsensusCfg` та `Snapshot`: параметри конфігурації групи свідків і структура-опис знімка для доглядання відсталих вузлів.
- `Input` та `Action`: зовнішні вхідні події (мережеві конверти, тики логічного годинника, локальні пропозиції, встановлення знімків) і побічні ефекти, які потрібно виконати (відправлення пакетів, послідовне фіксування, запит знімка).
- `Envelope` та `Msg`: повідомлення, якими вузли обмінюються, — запити на запис, відповіді на запис, сповіщення про рішення, доглядання та серцебиття.
- `SlotProposer`, `Register` та `Summary`: реалізації автомата станів пропозицій для одного слота та реєстратора зведень за інтервалами.
- `Slot`, `Step`, `ValueKey`, `Proposal` та `PriorityRng`: слоти журналу, номери логічних кроків, глобальні ідентифікатори значень, упорядковані за пріоритетом пропозиції та детермінований генератор випадкових чисел.
- `ConsensusErr` та `ConsensusResult`: визначення помилок перевірки конфігурації, множини учасників, обмеження навантаження, застарілих знімків і стиснення незафіксованих слотів.

## Залежності

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
