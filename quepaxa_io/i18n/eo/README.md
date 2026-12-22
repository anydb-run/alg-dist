# quepaxa_io

IO-nedependa unuronda konsensa motoro de la QuePaxa-atestgrupo.

Per eventa enigo kaj ago-eligilo ĝi malkuplas la retan kaj konservan tavolojn; la preferata ĉefnodo submetas fendon en unu rondo kiam ne ekzistas konfliktoj, aŭtomate revenas al plurcikla kunfluo laŭ hazarda prioritato dum nodoj konkuras aŭ parto estas reakirita, kaj subtenas kaptadon per batkoroj kaj instaladon per kunpremitaj momentbildoj.

## Ekzemplo de uzo

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Inicialigu la replikan statmaŝinon por ĉiu nodo de la atestgrupo.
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

  // La preferata ĉefnodo sinsekve submetas du komandojn per la unuronda rapida vojo.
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

  // Generu kunpremitan momentbildon de jam submetitaj fendoj kaj forigu la historian logon.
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

## Interfaca priskribo

- `Replica`: IO-nedependa replika statmaŝino de atestgrupo, kiu prilaboras `Input` per `step` kaj redonas liston de `Action`, kaj kiu tronkas jam submetitajn fendojn per `compact_through`.
- `ConsensusCfg` kaj `Snapshot`: parametraj agordoj de la atestgrupo kaj strukturo priskribanta momentbildon por kaptado de postrestantaj nodoj.
- `Input` kaj `Action`: eksteraj eventaj enigoj (retaj pakaĵoj, logikhorloĝaj tikoj, lokaj proponoj, momentbildaj instaladoj) kaj plenumotaj flankefikoj (sendado de pakaĵoj, sinsekva submetado, petado de momentbildoj).
- `Envelope` kaj `Msg`: mesaĝoj inter nodoj, inkluzive de registropetoj, registaraj respondoj, decidaj sciigoj, kaptadaj mesaĝoj kaj batkoroj.
- `SlotProposer`, `Register` kaj `Summary`: realigo de statmaŝino por proponi unu fendon kaj registrilo de intervalaj resumoj.
- `Slot`, `Step`, `ValueKey`, `Proposal` kaj `PriorityRng`: logikaj fendoj, logikaj paŝnumeroj, tutmondaj valoridentigiloj, proponoj ordigitaj laŭ prioritato kaj determinisma generatoro de hazardaj nombroj.
- `ConsensusErr` kaj `ConsensusResult`: difino

## Dependoj

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
