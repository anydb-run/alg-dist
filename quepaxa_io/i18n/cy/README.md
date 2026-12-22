# quepaxa_io

Peiriant cydffwyliant un rownd ar gyfer grŵp gwytnwyr QuePaxa heb ddrifftwr IO.

Drwy fewnbwn digwyddiadau a allbwn gweithredoedd mae'n gwahanu'r haen rhwydwaith a'r haen storio; pan nad oes gwrthdaro, mae'r prif nod ffafriol yn cyflwyno slot mewn un rownd, ac mae'n dychwelyd yn awtomatig i gydgyfeirio aml-rownd â blaenoriaeth ar hap pryd mae nodau'n cystadlu neu rhaniad yn cael ei adfer, gan gefnogi dilyn ymbelydredd a gosod snapshotiau cywasgedig.

## Enghraifft defnydd

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Cychwynnu'r peiriant cyflwr copïau ar gyfer pob nod yn y grŵp gwytnwyr.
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

  // Mae'r prif nod ffafriol yn cyflwyno dau orchymyn yn olynol drwy'r llwybr cyflym un rownd.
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

  // Cynhyrchu snapshot cywasgedig o'r slotiau a gyflwynwyd a chlirio'r logiau hanesyddol.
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

## Esboniad rhyngwyneb

- `Replica`: peiriant cyflwr copïau grŵp gwytnwyr heb IO, sy'n prosesu `Input` drwy `step` ac yn dychwelyd rhestr o `Action`, ac yn torri'r slotiau a gyflwynwyd drwy `compact_through`.
- `ConsensusCfg` a `Snapshot`: paramedrau cyfluniad y grŵp gwytnwyr a strwythur disgrifiad snapshot a ddefnyddir i ddilyn nodau sydd ar ôl.
- `Input` a `Action`: digwyddiadau mewnbwn allanol (envelopau rhwydwaith, tician cloc rhesymegol, cynigion lleol, gosod snapshotiau) a gweithredoedd eilaidd i'w cyflawni (anfon pecynnau, cyflwyno mewn trefn, gofyn am snapshot).
- `Envelope` a `Msg`: negeseuon a gyfnewir rhwng nodau, gan gynnwys gofynion cofnodi, atebion cofnodi, hysbysiadau penderfyniad, dilyniant ac ymbelydredd.
- `SlotProposer`, `Register` a `Summary`: gweithrediad peiriant cyflwr cynnig slot unigol a chofnodwr crynodeb cyfnod.
- `Slot`, `Step`, `ValueKey`, `Proposal` a `PriorityRng`: slotiau log, rhif cam rhesymegol, adnabyddiadau gwerth cyffredinol, cynigion wedi'u trefnu yn ôl blaenoriaeth a chynhyrchydd rhifau ar hap pendant.
- `ConsensusErr` a `ConsensusResult`: diffiniadau camgymeriadau ar gyfer dilysu cyfluniad, casgliad aelodau, terfyn uchaf y llwyth, snapshotiau hwedïol a chywasgu heb ei gyflwyno.

## Dibyniaethau

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
