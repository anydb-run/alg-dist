# quepaxa_io

An IO-free QuePaxa witness-group single-round consensus engine.

Decouples the network and storage layers via event inputs and action outputs. The preferred primary commits slots in a single round when no conflicts exist; during node contention or partition recovery it automatically falls back to multi-round random-priority convergence. Supports heartbeat catch-up, write-ahead persistence actions, checksummed compact-snapshot installation, and explicit state recovery.

## Usage Example

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, PersistMode, PersistRecord, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());
  let mut disk_map: HashMap<NodeId, Vec<PersistRecord>> = HashMap::with_capacity(member_li.len());

  for &id in &member_li {
    let cfg = ConsensusCfg {
      self_id: id,
      member_li: member_li.clone(),
      retransmit_tick: 2,
      heartbeat_tick: 4,
      max_payload_byte: 4096,
    };
    replica_map.insert(id, Replica::new(cfg)?);
    disk_map.insert(id, Vec::new());
  }

  let leader = NodeId(1);
  let mut queue: VecDeque<Envelope> = VecDeque::new();
  let mut commit_li: Vec<(NodeId, Slot, Vec<u8>)> = Vec::new();
  let mut ack_li = Vec::new();

  // The preferred primary commits two commands consecutively via the single-round fast path.
  for cmd in [b"set:alpha=1".as_slice(), b"set:beta=2".as_slice()] {
    if let (Some(rep), Some(disk)) = (replica_map.get_mut(&leader), disk_map.get_mut(&leader)) {
      for act in rep.step(Input::Propose {
        payload: cmd.to_vec(),
      })? {
        match act {
          Action::Persist {
            id,
            mode,
            records,
            then,
          } => {
            match mode {
              PersistMode::Append => disk.extend(records),
              PersistMode::Replace => *disk = records,
            }
            queue.extend(then);
            ack_li.push((leader, id));
          }
          Action::Send(env) => queue.push_back(env),
          Action::Commit { slot, payload, .. } => commit_li.push((leader, slot, payload)),
          Action::NeedSnapshot { .. } => {}
        }
      }
    }

    while !ack_li.is_empty() || !queue.is_empty() {
      for (node, pid) in ack_li.drain(..) {
        if let Some(rep) = replica_map.get_mut(&node) {
          let _ = rep.step(Input::Persisted(pid))?;
        }
      }
      if let Some(env) = queue.pop_front() {
        let target = env.to;
        if let (Some(rep), Some(disk)) = (replica_map.get_mut(&target), disk_map.get_mut(&target)) {
          for act in rep.step(Input::Msg(env))? {
            match act {
              Action::Persist {
                id,
                mode,
                records,
                then,
              } => {
                match mode {
                  PersistMode::Append => disk.extend(records),
                  PersistMode::Replace => *disk = records,
                }
                queue.extend(then);
                ack_li.push((target, id));
              }
              Action::Send(next) => queue.push_back(next),
              Action::Commit { slot, payload, .. } => commit_li.push((target, slot, payload)),
              Action::NeedSnapshot { .. } => {}
            }
          }
        }
      }
    }
  }

  // Generate a committed-slot snapshot with a CRC32 checksum and an atomic-replacement action.
  if let (Some(rep), Some(disk)) = (replica_map.get_mut(&leader), disk_map.get_mut(&leader)) {
    let (snap, action) = rep.compact_through(Slot(1), b"state-v2".to_vec())?;
    if let Action::Persist { mode: PersistMode::Replace, records, .. } = action {
      *disk = records;
    }
    println!(
      "leader fast_path={} committed={:?} snap_through={:?} crc32={:#x} total_commit={}",
      rep.fast_path_count(),
      rep.committed_slot(),
      snap.through_slot,
      snap.crc32,
      commit_li.len()
    );
  }

  Ok(())
}
```

## API

- `Replica`: An IO-free witness-group replica state machine. Processes `Input` events via `step` and returns a list of `Action`s; generates a verified snapshot and atomic-replacement action via `compact_through`; recovers state from persisted records and an explicit clock via `recover`; exports a full checkpoint via `export_checkpoint`.
- `ConsensusCfg` and `Snapshot`: Witness-group configuration parameters and a snapshot structure carrying an IEEE CRC32 checksum (`Snapshot::new`, `Snapshot::verify`, `crc32`).
- `PersistId`, `PersistMode`, and `PersistRecord`: Write-ahead persistence tokens, append-or-atomic-replacement modes, and replayable persistence records (registers, resolutions, commit watermarks, sequence watermarks, snapshots, checkpoint metadata).
- `Input` and `Action`: External input events (network envelopes, logical-clock ticks, local proposals, snapshot installations, persistence-completion acknowledgments) and pending side effects (send after write-ahead persistence, immediate send, in-order commit, snapshot request).
- `Envelope` and `Msg`: record requests, record responses, decision notifications, catch-up, and heartbeat messages exchanged between nodes.
- `SlotProposer`, `Register`, and `Summary`: implementations of the single-slot proposal state machine and interval summary recorder.
- `Slot`, `Step`, `ValueKey`, `Proposal`, and `PriorityRng`: log slot, logical step number, global value identifier, priority-ordered proposal, and deterministic random number generator.
- `ConsensusErr` and `ConsensusResult`: Error definitions for configuration validation, member-set checks, load limit, stale snapshot, uncommitted compaction, snapshot verification failure, and member mismatch.

## Dependencies

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
