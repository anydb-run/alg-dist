# quepaxa_io

Муҳаррики якдавраи консенсуси гурӯҳи шоҳидони QuePaxa бе драйвери IO.

Бо ҷудо кардани қабатҳои шабака ва захира тавассути воридоти ҳодисаҳо ва баромади амалҳо, гиреҳи асосии афзалиятнок ҳангоми набудани низоъ слотро дар як давра тасдиқ мекунад, ҳангоми рақобати гиреҳҳо ё барқароршавии тақсимкунӣ ба таври худкор ба ҳамгироии чандавра бо афзалияти тасодуфӣ бармегардад ва пайгирии задани дил ва насби фишурдакунии суратҳоро дастгирӣ мекунад.

## Мисоли истифода

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Барои ҳар як гиреҳи гурӯҳи шоҳидон мошини ҳолати нусхабардориро оғоз кардан.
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

  // Гиреҳи асосии афзалиятнок тавассути роҳи тези якдавра пайдарпай ду фармонро тасдиқ мекунад.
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

  // Сурати фишурдашудаи слотҳои тасдиқшударо тавлид карда, журналҳои таърихиро тоза кардан.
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

## Шарҳи интерфейс

- `Replica`: мошини ҳолати нусхабардории гурӯҳи шоҳидони бе IO; тавассути `step` воридоти `Input`-ро коркард карда, рӯйхати `Action`-ро бармегардонад ва тавассути `compact_through` слотҳои тасдиқшударо кӯтоҳ мекунад.
- `ConsensusCfg` ва `Snapshot`: параметрҳои конфигуратсияи гурӯҳи шоҳидон ва сохтори тавсифи сурат барои пайгирии гиреҳҳои қафомонда.
- `Input` ва `Action`: ҳодисаҳои воридотии беруна (пӯсти шабакавӣ, зарбаи соати мантиқӣ, пешниҳоди маҳаллӣ, насби сурат) ва таъсирҳои ҷонибие, ки бояд иҷро шаванд (фиристодани паём, тасдиқ ба тартиб, дархости сурат).
- `Envelope` ва `Msg`: паёмҳои байни гиреҳҳо ивазшаванда, аз ҷумла дархости сабт, посухи сабт, огоҳии қарор, пайгирӣ ва паёми задани дил.
- `SlotProposer`, `Register` ва `Summary`: татбиқи мошини ҳолати пешниҳоди якслота ва сабткунандаи хулосаи фосилавӣ.
- `Slot`, `Step`, `ValueKey`, `Proposal` ва `PriorityRng`: слоти журнал, рақами қадами мантиқӣ, шиносаи глобалии арзиш, пешниҳодҳои тибқи афзалият тартибдодашуда ва тавлидкунандаи рақамҳои тасодуфии муайян.
- `ConsensusErr` ва `ConsensusResult`: таърифи хатоҳо, аз ҷумла санҷиши конфигуратсия, маҷмӯи аъзо, ҳадди бор, сурати муҳлатгузашта ва фишурдакунии тасдиқнашуда.

## Вобастагиҳо

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
