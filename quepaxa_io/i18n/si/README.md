# quepaxa_io

IO ධාවක රහිත QuePaxa සාක්ෂිකරු කණ්ඩායමක එක-වට සම්මුති ඉංජිනය.

සිදුවීම් ආදානය සහ ක්‍රියා ආදානය මඟින් ජාල ස්තරය හා ගබඩා ස්තරය වෙන් කරයි. ප්‍රමුඛ ප්‍රධාන නෝඩයට ගැටුම් නොමැති විට එක වටයකින් ස්ලොට් භාර දිය හැකි අතර, නෝඩ තරගකාරීත්වය හෝ විභාජනය ප්‍රතිස්ථාපනය වන විට ස්වයංක්‍රීයව බහු-වට අහඹු ප්‍රමුඛතා අභිසරණයට ආපසු යයි. හෘදස්පන්දන පසුතැවීම සහ ස්නැප්ෂොට් සංකෝචන ස්ථාපනය ද සහාය දක්වයි.

## භාවිත උදාහරණය

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // සාක්ෂිකරු කණ්ඩායමේ සෑම නෝඩයක් සඳහා පිටපත් තත්ත්ව යන්ත්‍රය ආරම්භ කරන්න.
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

  // ප්‍රමුඛ ප්‍රධාන නෝඩය එක-වට වේගවත් මාර්ගය හරහා අඛණ්ඩව අණ දෙකක් භාර දෙයි.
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

  // භාර දී ඇති ස්ලොට්වල සංකෝචිත ස්නැප්ෂොට් නිර්මාණය කර ඉතිහාස ලොග් පිරිසිදු කරන්න.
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

## අතුරුමුහුණත් විස්තරය

- `Replica`: IO රහිත සාක්ෂිකරු කණ්ඩායමේ පිටපත් තත්ත්ව යන්ත්‍රයකි. `step` මඟින් `Input` සැකසීමෙන් `Action` ලැයිස්තුවක් ආපසු ලබා දෙයි. `compact_through` මඟින් භාර දී ඇති ස්ලොට් කපා දමයි.
- `ConsensusCfg` සහ `Snapshot`: සාක්ෂිකරු කණ්ඩායමේ වින්‍යාස පරාමිති සහ පසුපසට වැටී ඇති නෝඩයන්ට පසුතැවීම සඳහා භාවිත කරන ස්නැප්ෂොට් විස්තර ව්‍යුහය.
- `Input` සහ `Action`: බාහිර ආදාන සිදුවීම් (ජාල ඇසුරුම්, තාර්කික ඔරලෝසු ටික්, දේශීය යෝජනා, ස්නැප්ෂොට් ස්ථාපනය) සහ ක්‍රියාත්මක කළ යුතු අතුරු-ප්‍රතිවිපාක (පැකට් යැවීම, අනුපිළිවෙළින් භාර දීම, ස්නැප්ෂොට් ඉල්ලීම).
- `Envelope` සහ `Msg`: නෝඩ අතර හුවමාරු කරන ලද ඉල්ලීම් සටහන්, පිළිතුරු සටහන්, තීරණ දැනුම්දීම්, පසුතැවීම සහ හෘදස්පන්දන පණිවිඩ.
- `SlotProposer`, `Register` සහ `Summary`: එක-ස්ලොට් යෝජනා තත්ත්ව යන්ත්‍රය සහ අන්තරාල සාරාංශ සටහන්කරණයේ ක්‍රියාත්මක කිරීම.
- `Slot`, `Step`, `ValueKey`, `Proposal` සහ `PriorityRng`: ලොග් ස්ලොට්, තාර්කික පියවර අංක, සමස්ත
- `ConsensusErr` සහ `ConsensusResult`: වින්‍යාස සත්‍යාපනය, සාමාජික කට්ටලය, පැටවුම් උඩු සීමාව, කල් ඉකුත් වූ ස්නැප්ෂොට් සහ ඉදිරිපත් නොකළ සම්පීඩනය වැනි දෝෂ අර්ථ දැක්වීම්.

## යැපීම්

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
