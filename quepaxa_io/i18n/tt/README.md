# quepaxa_io

IO драйверы булмаган QuePaxa шаһитлар төркеме бер раундлы консенсус механизмы.

Вакыйга керүе һәм гамәл чыгуы аша челтәр белән саклау катламнарын аерып, өстенлекле төп төен конфликт булмаганда бер раундта слотларны тәкъдим итә, төеннәр ярышканда яки бүленеш беткәч автоматик рәвештә берничә раундлы очраклы өстенлекле якынлашуга күчә, шулай ук йөрәк тибеше аша куып җитүне һәм снимокларны кысып урнаштыруны хуплый.

## Куллану мисалы

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Шаһитлар төркеменең һәр төене өчен реплика халәт машинасын башлангыч хәлгә китерү.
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

  // Өстенлекле төп төен бер раундлы тиз юл аша ике боерыкны эзлекле рәвештә тәкъдим итә.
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

  // Тәкъдим ителгән слотларның кысылган снимогын булдыру һәм тарихи журналларны чистарту.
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

## Интерфейс аңлатмасы

- `Replica`: IO драйверы булмаган шаһитлар төркеме репликасының халәт машинасы; `step` аша `Input`ны эшкәртә һәм `Action` исемлеген кайтара, ә `compact_through` аша тәкъдим ителгән слотларны кисеп ташлый.
- `ConsensusCfg` һәм `Snapshot`: шаһитлар төркеме конфигурациясе параметрлары һәм артта калган төеннәрне куып җитү өчен кулланыла торган снимок тасвирламасы структурасы.
- `Input` һәм `Action`: тышкы керү вакыйгалары (челтәр конвертлары, логик сәгать тибешләре, җирле тәкъдимнәр, снимокларны урнаштыру) һәм башкарылырга тиешле ярдәмче гамәлләр (хәбәр җибәрү, эзлекле рәвештә тәкъдим итү, снимок сорау).
- `Envelope` һәм `Msg`: төеннәр арасында алмашыла торган теркәү соравы, теркәү җавабы, карар белдерүе, куып җитү һәм йөрәк тибеше хәбәрләре.
- `SlotProposer`, `Register` һәм `Summary`: бер слотлы тәкъдим халәт машинасы һәм интервал йомгакларын теркәү механизмының гамәлгә ашырылышы.
- `Slot`, `Step`, `ValueKey`, `Proposal` һәм `PriorityRng`: журнал слоты, логик адым номеры, глобаль кыйммәт идентификаторы, өстенлек буенча тәртипкә салынган тәкъдимнәр һәм детерминистик очраклы саннар генераторы.
- `ConsensusErr` һәм `ConsensusResult`: конфигурация тикшерүе, әгъзалар җыелмасы, йөкләнеш чиге, вакыты үткән снимок һәм тәкъдим ителмәгән кысу кебек хаталар билгеләмәләре.

## Бәйлелекләр

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
