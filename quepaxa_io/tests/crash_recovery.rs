use std::collections::{BTreeMap, VecDeque};

use aok::{OK, Void};
use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{
  Action, ConsensusCfg, ConsensusErr, DropReason, Envelope, Input, PersistId, PersistMode,
  PersistRecord, Replica, Slot, Snapshot, crc32,
};

#[ctor::ctor(unsafe)]
fn _log_init() {
  log_init::init();
}

fn cfg_for(id: NodeId, member_li: &[NodeId]) -> ConsensusCfg {
  ConsensusCfg {
    self_id: id,
    member_li: member_li.to_vec(),
    retransmit_tick: 2,
    heartbeat_tick: 4,
    max_payload_byte: 4096,
  }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CrashMode {
  None,
  BeforePersist,
  AfterPersistDropReplies,
  AfterPersistSendReplies,
}

struct CrashCluster {
  node_li: Vec<NodeId>,
  replica_map: HashMap<NodeId, Replica>,
  disk_map: HashMap<NodeId, Vec<PersistRecord>>,
  committed_map: BTreeMap<Slot, Vec<u8>>,
  highest_commit_map: HashMap<NodeId, Slot>,
  queue: VecDeque<Envelope>,
  next_crash: Option<(NodeId, CrashMode)>,
  crash_count: usize,
}

impl CrashCluster {
  fn new(count: u64) -> Self {
    let node_li: Vec<NodeId> = (1..=count).map(NodeId).collect();
    let mut replica_map = HashMap::with_capacity(node_li.len());
    let mut disk_map = HashMap::with_capacity(node_li.len());
    for &id in &node_li {
      replica_map.insert(id, Replica::new(cfg_for(id, &node_li)).unwrap());
      disk_map.insert(id, Vec::new());
    }
    Self {
      node_li,
      replica_map,
      disk_map,
      committed_map: BTreeMap::new(),
      highest_commit_map: HashMap::new(),
      queue: VecDeque::new(),
      next_crash: None,
      crash_count: 0,
    }
  }

  fn restart(&mut self, node: NodeId) {
    let tick_now = self.replica_map[&node].tick_now().saturating_add(1);
    let disk = self.disk_map[&node].clone();
    let prev_committed = self.highest_commit_map.get(&node).copied();
    let recovered = Replica::recover(cfg_for(node, &self.node_li), &disk, tick_now).unwrap();
    // Committed prefix recorded durably must never shrink across restarts.
    if let (Some(prev), Some(now)) = (prev_committed, recovered.committed_slot()) {
      assert!(
        now >= prev,
        "node {node} committed prefix shrank from {prev} to {now}"
      );
    }
    assert_eq!(recovered.member_li(), self.node_li.as_slice());
    assert!(recovered.tick_now() >= tick_now);
    self.replica_map.insert(node, recovered);
    self.crash_count += 1;
  }

  fn record_commit(&mut self, node: NodeId, slot: Slot, payload: Vec<u8>) {
    if let Some(existing) = self.committed_map.get(&slot) {
      assert_eq!(
        existing, &payload,
        "conflicting decision at {slot} on node {node}"
      );
    } else {
      self.committed_map.insert(slot, payload);
    }
    self
      .highest_commit_map
      .entry(node)
      .and_modify(|s| *s = (*s).max(slot))
      .or_insert(slot);
  }

  fn apply_act(&mut self, node: NodeId, act_li: Vec<Action>) {
    let mut ack_li: Vec<PersistId> = Vec::new();
    let mut crashed = false;
    for act in act_li {
      if crashed {
        break;
      }
      match act {
        Action::Persist {
          id,
          mode,
          records,
          then,
        } => {
          let crash = self
            .next_crash
            .take_if(|(target, _)| *target == node)
            .map_or(CrashMode::None, |(_, m)| m);
          match crash {
            CrashMode::BeforePersist => {
              // Power loss before durability: drop records and gated replies, then recover.
              self.restart(node);
              crashed = true;
            }
            CrashMode::AfterPersistDropReplies => {
              self.write_disk(node, mode, records);
              self.restart(node);
              crashed = true;
            }
            CrashMode::AfterPersistSendReplies => {
              self.write_disk(node, mode, records);
              self.queue.extend(then);
              self.restart(node);
              crashed = true;
            }
            CrashMode::None => {
              self.write_disk(node, mode, records);
              self.queue.extend(then);
              ack_li.push(id);
            }
          }
        }
        Action::Send(env) => self.queue.push_back(env),
        Action::Commit { slot, payload, .. } => self.record_commit(node, slot, payload),
        Action::SnapshotInstalled(_) | Action::Dropped { .. } | Action::NeedSnapshot { .. } => {}
      }
    }
    if !crashed {
      for id in ack_li {
        let follow = self
          .replica_map
          .get_mut(&node)
          .unwrap()
          .step(Input::Persisted(id))
          .unwrap();
        if !follow.is_empty() {
          self.apply_act(node, follow);
        }
      }
    }
  }

  fn write_disk(&mut self, node: NodeId, mode: PersistMode, records: Vec<PersistRecord>) {
    let disk = self.disk_map.entry(node).or_default();
    match mode {
      PersistMode::Append => disk.extend(records),
      PersistMode::Replace => *disk = records,
    }
  }

  fn propose(&mut self, node: NodeId, payload: &[u8]) {
    let act_li = self
      .replica_map
      .get_mut(&node)
      .unwrap()
      .step(Input::Propose {
        payload: payload.to_vec(),
      })
      .unwrap();
    self.apply_act(node, act_li);
  }

  fn tick_all(&mut self) {
    let id_li = self.node_li.clone();
    for id in id_li {
      let act_li = self
        .replica_map
        .get_mut(&id)
        .unwrap()
        .step(Input::Tick)
        .unwrap();
      self.apply_act(id, act_li);
    }
  }

  fn drain(&mut self, limit: usize) {
    let mut n = 0usize;
    while let Some(env) = self.queue.pop_front() {
      if n >= limit {
        break;
      }
      n += 1;
      let target = env.to;
      let act_li = self
        .replica_map
        .get_mut(&target)
        .unwrap()
        .step(Input::Msg(env))
        .unwrap();
      self.apply_act(target, act_li);
    }
  }

  fn settle(&mut self, rounds: usize) {
    for _ in 0..rounds {
      self.tick_all();
      self.drain(4_000);
    }
  }

  fn run_crash_matrix(&mut self) {
    let modes = [
      CrashMode::BeforePersist,
      CrashMode::AfterPersistDropReplies,
      CrashMode::AfterPersistSendReplies,
    ];
    let n = self.node_li.len();
    for (i, mode) in modes.into_iter().enumerate() {
      let target = self.node_li[(i + 1) % n];
      self.next_crash = Some((target, mode));
      let proposer = self.node_li[i % n];
      self.propose(proposer, format!("crash-{n}-{i}").as_bytes());
      self.settle(16);
    }

    // Verify snapshot compaction crash before and after Replace.
    let snap_node = self.node_li[0];
    let committed = self.replica_map[&snap_node].committed_slot().unwrap();
    let (snap, replace_act) = self
      .replica_map
      .get_mut(&snap_node)
      .unwrap()
      .compact_through(committed, b"ckpt-bytes".to_vec())
      .unwrap();
    assert!(snap.verify());
    // Simulate crash BEFORE Replace reaches disk: old durable log still recovers safely.
    self.restart(snap_node);
    assert!(self.replica_map[&snap_node].next_commit_slot() > committed);

    // Apply Replace durably and recover again: snapshot frontier is preserved.
    let before_next = self.replica_map[&snap_node].next_commit_slot();
    self.apply_act(snap_node, vec![replace_act]);
    self.restart(snap_node);
    assert!(self.replica_map[&snap_node].next_commit_slot() >= before_next);
    assert!(self.replica_map[&snap_node].snap_through() >= Some(committed));

    // Confirm progress continues cleanly after snapshot + crashes.
    let count_before = self.committed_map.len();
    self.propose(self.node_li[0], b"post-crash-progress");
    self.settle(16);
    assert!(self.committed_map.len() > count_before);
    assert!(self.crash_count >= 5);
  }
}

#[test]
fn five_node_crash_recovery_zero_divergence() -> Void {
  let mut sim = CrashCluster::new(5);
  sim.run_crash_matrix();
  OK
}

#[test]
fn nine_node_crash_recovery_zero_divergence() -> Void {
  let mut sim = CrashCluster::new(9);
  sim.run_crash_matrix();
  OK
}

#[test]
fn install_snapshot_crash_and_validation() -> Void {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut rep = Replica::new(cfg_for(NodeId(5), &member_li))?;

  // Corrupted snapshot is rejected without mutating replica state.
  let mut bad = Snapshot::new(Slot(4), b"good-state".to_vec());
  bad.state_byte[0] ^= 0xFF;
  assert!(!bad.verify());
  assert_eq!(
    rep.step(Input::InstallSnapshot(bad)).unwrap_err(),
    ConsensusErr::CorruptSnapshot
  );
  assert_eq!(rep.next_commit_slot(), Slot(0));
  assert_eq!(rep.snap_through(), None);

  // Valid snapshot emits atomic Replace before updating durable state.
  let good = Snapshot::new(Slot(4), b"good-state".to_vec());
  assert_eq!(good.crc32, crc32(b"good-state"));
  let act_li = rep.step(Input::InstallSnapshot(good.clone()))?;
  assert!(matches!(
    act_li.first(),
    Some(Action::Persist {
      mode: PersistMode::Replace,
      ..
    })
  ));

  // Crash before Replace: recovering from empty disk keeps frontier 0 safely.
  let r_before = Replica::recover(cfg_for(NodeId(5), &member_li), &[], 10)?;
  assert_eq!(r_before.next_commit_slot(), Slot(0));

  // Crash after Replace: recovering preserves snapshot slot and explicit clock.
  let records = match &act_li[0] {
    Action::Persist { records, .. } => records.clone(),
    _ => panic!("expected Persist"),
  };
  let r_after = Replica::recover(cfg_for(NodeId(5), &member_li), &records, 42)?;
  assert_eq!(r_after.next_commit_slot(), Slot(5));
  assert_eq!(r_after.snap_through(), Some(Slot(4)));
  assert_eq!(r_after.tick_now(), 42);

  // Mismatched member set is rejected explicitly on recovery.
  let wrong_members: Vec<NodeId> = vec![NodeId(1), NodeId(2), NodeId(5)];
  assert_eq!(
    Replica::recover(cfg_for(NodeId(5), &wrong_members), &records, 42).unwrap_err(),
    ConsensusErr::MemberMismatch
  );

  // Corrupt snapshot inside durable log is rejected on recovery.
  let mut bad_records = records;
  for rec in &mut bad_records {
    if let PersistRecord::Snapshot(s) = rec {
      s.crc32 ^= 1;
    }
  }
  assert_eq!(
    Replica::recover(cfg_for(NodeId(5), &member_li), &bad_records, 42).unwrap_err(),
    ConsensusErr::CorruptSnapshot
  );

  // Verify InstallSnapshot does NOT advance in-memory state before Persisted arrives,
  // and StorageFailed permanently fences the replica without mutating state.
  let mut rep2 = Replica::new(cfg_for(NodeId(5), &member_li))?;
  let (prop_key, prop_acts) = rep2.propose(b"in-flight".to_vec())?;
  assert!(!prop_acts.is_empty());
  let snap_acts = rep2.step(Input::InstallSnapshot(good))?;
  assert_eq!(rep2.next_commit_slot(), Slot(0));
  assert_eq!(rep2.snap_through(), None);
  let snap_pid = match &snap_acts[0] {
    Action::Persist { id, .. } => *id,
    _ => panic!("expected Replace Persist"),
  };

  // Feed StorageFailed: replica permanently fences and drops unfinished proposal.
  let fenced_acts = rep2.step(Input::StorageFailed)?;
  assert!(rep2.is_fenced());
  assert_eq!(rep2.snap_through(), None);
  assert_eq!(rep2.next_commit_slot(), Slot(0));
  assert!(fenced_acts.contains(&Action::Dropped {
    key: prop_key,
    slot: Some(Slot(0)),
    reason: DropReason::Fenced,
  }));
  assert_eq!(
    rep2.propose(b"after-fence".to_vec()).unwrap_err(),
    ConsensusErr::Fenced
  );
  assert_eq!(
    rep2.step(Input::Persisted(snap_pid)).unwrap_err(),
    ConsensusErr::Fenced
  );
  assert_eq!(
    rep2.compact_through(Slot(0), Vec::new()).unwrap_err(),
    ConsensusErr::Fenced
  );
  OK
}
