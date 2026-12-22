# quepaxa_io

IO ھەيدەتكۈچىسى يوق QuePaxa گۇۋاھچىلار گۇرۇپپىسىنىڭ بىر ئايلانمىلىق ماقۇللىشىش ماتورى.

ۋەقە كىرگۈزۈش ۋە ھەرىكەت چىقىرىش ئارقىلىق تور قەۋىتى بىلەن ساقلاش قەۋىتىنى بوشىتىدۇ؛ تاللانما باش تۈگۈن زىددىيەت بولمىغاندا بىر ئايلانمىدا ئورۇنلارنى تاپشۇرىدۇ، تۈگۈنلەر رىقابەتلىشسە ياكى بۆلۈنۈش ئەسلىگە كەلسە ئاپتوماتىك ھالدا كۆپ ئايلانمىلىق تاسادىپىي ئالدىنقى ئورۇنغا يېقىنلىشىشقا قايتىدۇ، يۈرەك سوقۇشى قوغلاش ۋە سىنپىرلانغان سىنارىيە ئورنىتىشنىمۇ قوللايدۇ.

## ئىشلىتىش مىسالى

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // گۇۋاھچىلار گۇرۇپپىسىدىكى ھەر بىر تۈگۈننىڭ كۆچۈرمىگەن ھالەت ماشىنىسىنى دەسلەپلەشتۈرۈش.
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

  // تاللانما باش تۈگۈن بىر ئايلانمىلىق تېز يول ئارقىلىق ئۇدا ئىككى بۇيرۇقنى تاپشۇرىدۇ.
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

  // تاپشۇرۇلغان ئورۇنلارنىڭ سىنپىرلانغان سىنارىيەسىنى ھاسىل قىلىپ، تارىخىي خاتىرىلەرنى تازىلاش.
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

## ئارائۈزلۈك چۈشەندۈرۈشى

- `Replica`: IO يوق گۇۋاھچىلار گۇرۇپپىسىنىڭ كۆچۈرمىگەن ھالەت ماشىنىسى؛ `step` ئارقىلىق `Input` نى بىر تەرەپ قىلىپ `Action` تىزىملىكىنى قايتۇرىدۇ، `compact_through` ئارقىلىق تاپشۇرۇلغان ئورۇنلارنى قىسقارتىدۇ.
- `ConsensusCfg` ۋە `Snapshot`: گۇۋاھچىلار گۇرۇپپىسىنىڭ تەڭشەك پارامېتىرلىرى ۋە كەينىدە قالغان تۈگۈنلەرنى قوغلاشقا ئىشلىتىلىدىغان سىنارىيە تەسۋىر قۇرۇلمىسى.
- `Input` ۋە `Action`: سىرتقى كىرگۈزۈش ۋەقەلىرى (تور قاپلىمىسى، مەنتىقىۋى سائەت تىكلىمىسى، يەرلىك تەكلىپ، سىنارىيە ئورنىتىش) ۋە ئىجرا قىلىنىدىغان تەسىرلەر (ئۇچۇر يوللاش، تەرتىپ بويىچە تاپشۇرۇش، سىنارىيە تەلەپ قىلىش).
- `Envelope` ۋە `Msg`: تۈگۈنلەر ئارىسىدا ئالماشتۇرۇلىدىغان تىزىمغا ئېلىش تەلەپلىرى، تىزىمغا ئېلىش جاۋابلىرى، قارار ئ
- `SlotProposer`、`Register` ۋە `Summary`：بىر ئورۇنلۇق تەكلىپ ھالەت ماشىنىسى ۋە ئارىلىق خۇلاسە خاتىرىلىگۈچنىڭ ئەمەلگە ئاشۇرۇلۇشى.
- `Slot`、`Step`、`ValueKey`、`Proposal` ۋە `PriorityRng`：لوگ ئورنى، لوگىكىلىق قەدەم نومۇرى، ئومۇمىي قىممەت كۆرسەتكۈچى، ئالدىنقى ئورۇن بويىچە تەرتىپلىگەن تەكلىپلەر ۋە بەلگىلىك تاسادىپىي سان ھاسىللىغۇچ.
- `ConsensusErr` ۋە `ConsensusResult`：تەڭشەك تەكشۈرۈش، ئەزالار توپلىمى، يۈك چەكلىمىسى، ۋاقتى ئۆتكەن سنىپ ۋە تەسلىملەنمىغان زىچلاشتۇرۇش قاتارلىق خاتالىق ئېنىقلىمىلىرى.

## بېقىنىش مۇناسىۋەتلىرى

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
