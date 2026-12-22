# quepaxa_io

QuePaxa witness group single-round consensus engine na walang IO driver.

Pinaghihiwalay nito ang network at storage layer sa pamamagitan ng event input at action output. Kapag walang salungatan, isusumite ng preferred primary node ang slot sa isang round; kapag may kompetisyon ng node o pagbawi mula sa partition, awtomatikong babalik ito sa multi-round random priority convergence, at sinusuportahan din ang heartbeat catch-up at compressed snapshot installation.

## Halimbawa ng Pagagamit

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Paunang i-initialize ang replica state machine para sa bawat node ng witness group.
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

  // Isusumite ng preferred primary node ang dalawang command nang sunud-sunod sa pamamagitan ng single-round fast path.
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

  // Gumawa ng compressed snapshot ng mga na-submit na slot at linisin ang mga lumang log.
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

## Paliwanag sa Interface

- `Replica`: replica state machine para sa witness group na walang IO; pinoproseso nito ang `Input` sa pamamagitan ng `step` at nagbabalik ng listahan ng `Action`, at pinuputol ang mga na-submit na slot sa pamamagitan ng `compact_through`.
- `ConsensusCfg` at `Snapshot`: mga parameter ng configuration para sa witness group at istraktura ng snapshot na ginagamit sa catch-up ng mga nahuhuling node.
- `Input` at `Action`: mga panlabas na input event (network envelope, logic clock tick, lokal na proposal, snapshot installation) at mga side effect na dapat isagawa (pagpadala ng packet, pag-submit nang sunud-sunod, paghiling ng snapshot).
- `Envelope` at `Msg`: mga mensaheng ipinagpapalit sa pagitan ng mga node, kabilang ang record request, record response, resolution notice, catch-up, at heartbeat.
- `SlotProposer`, `Register`, at `Summary`: implementasyon ng single-slot proposal state machine at interval summary recorder.
- `Slot`, `Step`, `ValueKey`, `Proposal`, at `PriorityRng`: log slot, logical step number, global value identifier, mga proposal na nakaayos ayon sa priority, at deterministic random number generator.
- `ConsensusErr` at `ConsensusResult`: mga kahulugan ng error para sa configuration validation, member set, payload limit, expired na snapshot, at hindi pa na-submit na compression.

## Mga Dependency

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
