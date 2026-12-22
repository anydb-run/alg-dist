# quepaxa_io

QuePaxa-samþykki vél fyrir vottunarbólk sem keyrir í einni umferð án IO-drifara.

Aðskilur net- og geymslulögur með atburðainntaki og aðgerðaúttaki; forsýndi aðalhnúturinn leggur slot fram í einni umferð þegar engin áreksta eru, fer sjálfkrafa yfir í fleiri umferðir með handahófskenndum forgangi við keppni hnúta eða endurheimt flókkunar, og styður hjartsláttaruppfyllingu og uppsetningu samþjappaðra myndskeiða.

## Dæmi um notkun

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Stilla afritunarástandsvél fyrir hvern hnút í vottunarbólginu.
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

  // Forsýndi aðalhnúturinn leggur tvær skipanir fram í röð í gegnum eina umferðarhraðaleið.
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

  // Búa til samþjappað myndskeið af lögðum slötum og hreinsa eldri dagbækur.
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

## Skýring á viðmótum

- `Replica`: Afritunarástandsvél án IO fyrir vottunarbólk; vinnur úr `Input` með `step` og skilar lista yfir `Action`, og skammtar lögð slöt með `compact_through`.
- `ConsensusCfg` og `Snapshot`: Stillingar fyrir vottunarbólkið og uppbygging sem lýsir myndskeiði til að uppfylla hnúta sem hafa komið eftir.
- `Input` og `Action`: Atburðir frá ytri heimi (netumbúðir, sláttarmerki rökstíma, staðbundnar tillögur, uppsetning myndskeiða) og aukaverkanir til framkvæmda (senda skilaboð, leggja fram í röð, biðja um myndskeið).
- `Envelope` og `Msg`: Skilaboð sem hnútar skiptast á, þar á meðal skráðar beiðnir, skráð svör, ákvörðunartilkynningar, uppfyllingarskilaboð og hjartsláttarskilaboð.
- `SlotProposer`, `Register` og `Summary`: Framkvæmd ástandsvélar fyrir tillögur um eitt slot og skráningar fyrir yfirlit yfir bil.
- `Slot`, `Step`, `ValueKey`, `Proposal` og `PriorityRng`: Dagbókarslot, röknistigsnúmer, almennt gildisauðkenni, tillögur raðaðar eftir forgangi og ákvarðandi handahófsnúmeragerð.
- `ConsensusErr` og `ConsensusResult`: Skilgreiningar á villum, svo sem villur við stillingareftirlit, meðlimasafn, hámarksgagnaþyngd, úrelt myndskeið og ólögð samþjöppun.

## Fyrirframsetningar

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
