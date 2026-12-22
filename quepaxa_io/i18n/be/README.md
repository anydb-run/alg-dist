# quepaxa_io

Аднараўндавы кансэнсус-рухавік QuePaxa для групы сведкаў без IO-дырэктыв.

Дзякуючы раздзяленню сеткавага і захоўнага ўзроўняў праз уваход падзеяў і выхад дзеянняў, прэфарэнцыйны галоўны вузел без канфліктаў зацвярджае слот за адзін раўнд; пры канкурэнцыі вузлоў або аднаўленні пасля падзелу сістэма аўтаматычна пераходзіць да шматраўндавай згоды на аснове выпадковага парадку прыярытэтаў, а таксама падтрымлівае даганянне сэрцабіццём і ўсталяванне сціснутых здымкаў.

## Прыклад выкарыстання

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Ініцыялізаваць машыны стану рэплік для ўсіх вузлоў групы сведкаў.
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

  // Прэфарэнцыйны галоўны вузел паслядоўна зацвярджае дзве каманды праз хуткі шлях у адным раўндзе.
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

  // Стварыць сціснуты здымак зацверджаных слотаў і ачысціць гістарычныя журналы.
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

## Апісанне інтэрфейсаў

- `Replica`: машына стану рэплікі групы сведкаў без IO, якая апрацоўвае `Input` праз `step` і вяртае спіс `Action`, а праз `compact_through` абразае зацверджаныя слоты.
- `ConsensusCfg` і `Snapshot`: параметры канфігурацыі групы сведкаў і структура апісання здымка для даганання адсталых вузлоў.
- `Input` і `Action`: знешнія ўваходныя падзеі (сеткавыя канверты, тікі лагічных гадзіннікаў, лакальныя прапановы, усталяванне здымкаў) і дзеянні, якія трэба выканаць (адпраўка паведамленняў, паслядоўнае зацвярджэнне, запыт здымка).
- `Envelope` і `Msg`: паведамленні, якія абменьваюцца вузлы: запыты запісаў, адказы на запісы, апавешчанні аб рашэннях, даганянне і сінхронізацыя сэрцабіцця.
- `SlotProposer`, `Register` і `Summary`: рэалізацыя машыны стану прапановы для аднаго слота і рэестра зводных даных за інтэрвал.
- `Slot`, `Step`, `ValueKey`, `Proposal` і `PriorityRng`: слот журналу, нумар лагічнага кроку, глабальны ідэнтыфікатар значэння, прапановы, упарадкаваныя паводле прыярытэту, і генератар дэтэрмінаваных выпадковых лікаў.
- `ConsensusErr` і `ConsensusResult`: вызначэнні памылак, звязаных з праверкай канфігурацыі, наборам удзельнікаў, верхняй мяжай нагрузкі, састарэлымі здымкамі і незацверджаным сцісненнем.

## Залежнасці

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
