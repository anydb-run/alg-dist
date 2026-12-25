use std::collections::{BTreeMap, BTreeSet, VecDeque};

use aok::{OK, Void};
use ihash::{HashMap, HashMapExt, HashSet, HashSetExt};
use memento_hash::NodeId;
use quepaxa_io::{
  Action, ConfigCmd, ConsensusCfg, ConsensusErr, DropReason, Envelope, FIRST_STEP, Input,
  LEADER_PRIORITY, Msg, PersistId, PersistMode, PersistRecord, Proposal, Replica, Slot, Snapshot,
  Summary, ValueKey, VoterPhase, crc32,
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
        Action::SnapshotInstalled(_)
        | Action::ConfigChanged(_)
        | Action::Dropped { .. }
        | Action::NeedSnapshot { .. } => {}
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

  // Standard IEEE CRC32 ground-truth vectors match Snapshot::crc32.
  assert_eq!(crc32(b""), 0);
  assert_eq!(
    Snapshot::new(Slot(4), b"123456789".to_vec()).crc32,
    0xcbf4_3926
  );

  // Valid snapshot emits atomic Replace before updating durable state.
  let good = Snapshot::new(Slot(4), b"good-state".to_vec());
  assert!(good.verify());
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

struct ReconfigSim {
  genesis: Vec<NodeId>,
  node_li: Vec<NodeId>,
  learner_li: HashSet<NodeId>,
  replica_map: HashMap<NodeId, Replica>,
  disk_map: HashMap<NodeId, Vec<PersistRecord>>,
  decided_by_slot: BTreeMap<Slot, BTreeSet<Vec<u8>>>,
  blocked: HashSet<(NodeId, NodeId)>,
  queue: VecDeque<Envelope>,
  need_snap_li: Vec<(NodeId, NodeId, Slot)>,
}

impl ReconfigSim {
  fn new(genesis: &[NodeId]) -> Self {
    let mut replica_map = HashMap::with_capacity(genesis.len());
    let mut disk_map = HashMap::with_capacity(genesis.len());
    for &id in genesis {
      replica_map.insert(id, Replica::new(cfg_for(id, genesis)).unwrap());
      disk_map.insert(id, Vec::new());
    }
    Self {
      genesis: genesis.to_vec(),
      node_li: genesis.to_vec(),
      learner_li: HashSet::new(),
      replica_map,
      disk_map,
      decided_by_slot: BTreeMap::new(),
      blocked: HashSet::new(),
      queue: VecDeque::new(),
      need_snap_li: Vec::new(),
    }
  }

  fn add_candidate(&mut self, cand: NodeId) {
    let rep = Replica::new_learner(cfg_for(cand, &self.genesis)).unwrap();
    self.replica_map.insert(cand, rep);
    self.disk_map.insert(cand, Vec::new());
    self.learner_li.insert(cand);
    if !self.node_li.contains(&cand) {
      self.node_li.push(cand);
    }
  }

  fn isolate(&mut self, a: &[NodeId], b: &[NodeId]) {
    for &x in a {
      for &y in b {
        self.blocked.insert((x, y));
        self.blocked.insert((y, x));
      }
    }
  }

  fn heal(&mut self) {
    self.blocked.clear();
  }

  fn restart(&mut self, node: NodeId) {
    let tick_now = self.replica_map[&node].tick_now().saturating_add(1);
    let prev_committed = self.replica_map[&node].committed_slot();
    let disk = &self.disk_map[&node];
    let recovered = if self.learner_li.contains(&node) {
      Replica::recover_learner(cfg_for(node, &self.genesis), disk, tick_now).unwrap()
    } else {
      Replica::recover(cfg_for(node, &self.genesis), disk, tick_now).unwrap()
    };
    if let (Some(prev), Some(now)) = (prev_committed, recovered.committed_slot()) {
      assert!(now >= prev, "node {node} committed prefix shrank");
    }
    self.replica_map.insert(node, recovered);
  }

  fn apply_act(&mut self, node: NodeId, act_li: Vec<Action>) {
    let mut ack_li = Vec::new();
    for act in act_li {
      match act {
        Action::Persist {
          id,
          mode,
          records,
          then,
        } => {
          let disk = self.disk_map.entry(node).or_default();
          match mode {
            PersistMode::Append => disk.extend(records),
            PersistMode::Replace => *disk = records,
          }
          for env in then {
            if !self.blocked.contains(&(env.from, env.to)) {
              self.queue.push_back(env);
            }
          }
          ack_li.push(id);
        }
        Action::Send(env) => {
          if !self.blocked.contains(&(env.from, env.to)) {
            self.queue.push_back(env);
          }
        }
        Action::Commit { slot, payload, .. } => {
          let set = self.decided_by_slot.entry(slot).or_default();
          set.insert(payload);
          assert!(
            set.len() <= 1,
            "split brain at {slot}: {} distinct decisions",
            set.len()
          );
        }
        Action::NeedSnapshot { peer, through } => {
          self.need_snap_li.push((node, peer, through));
        }
        Action::SnapshotInstalled(_) | Action::ConfigChanged(_) | Action::Dropped { .. } => {}
      }
    }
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

  fn settle(&mut self, rounds: usize) {
    let ids = self.node_li.clone();
    for _ in 0..rounds {
      for &id in &ids {
        let acts = self
          .replica_map
          .get_mut(&id)
          .unwrap()
          .step(Input::Tick)
          .unwrap();
        self.apply_act(id, acts);
      }
      let mut n = 0usize;
      while let Some(env) = self.queue.pop_front() {
        if n >= 4_000 {
          break;
        }
        n += 1;
        if self.blocked.contains(&(env.from, env.to)) {
          continue;
        }
        let target = env.to;
        if let Some(rep) = self.replica_map.get_mut(&target) {
          let acts = rep.step(Input::Msg(env)).unwrap();
          self.apply_act(target, acts);
        }
      }
    }
  }
}

fn spoof_votes_from(
  sim: &mut ReconfigSim,
  from: NodeId,
  targets: &[NodeId],
  slot: Slot,
  cfg_epoch: u64,
) {
  let fake_prop = Proposal {
    priority: LEADER_PRIORITY,
    key: ValueKey {
      origin: from,
      seq: 999,
    },
    payload: b"rogue-vote".to_vec(),
  };
  for &to in targets {
    let req = Envelope {
      from,
      to,
      msg: Msg::RecordReq {
        slot,
        step: FIRST_STEP,
        cfg_epoch,
        proposal: fake_prop.clone(),
      },
    };
    let acts = sim
      .replica_map
      .get_mut(&to)
      .unwrap()
      .step(Input::Msg(req))
      .unwrap();
    sim.apply_act(to, acts);
    let reply = Envelope {
      from,
      to,
      msg: Msg::RecordReply {
        slot,
        req_step: FIRST_STEP,
        cfg_epoch,
        summary: Summary {
          step: FIRST_STEP,
          first: Some(fake_prop.clone()),
          prev_agg: Some(fake_prop.clone()),
        },
      },
    };
    let acts2 = sim
      .replica_map
      .get_mut(&to)
      .unwrap()
      .step(Input::Msg(reply))
      .unwrap();
    sim.apply_act(to, acts2);
  }
}

#[test]
fn if33_abc_to_abd_handoff_partitions_crashes_and_vote_rejection() -> Void {
  let (a, b, c, d) = (NodeId(1), NodeId(2), NodeId(3), NodeId(4));
  let mut sim = ReconfigSim::new(&[a, b, c]);

  // Commit initial slots 0..=2 in ABC.
  for i in 0..3 {
    let (_, acts) = sim
      .replica_map
      .get_mut(&a)
      .unwrap()
      .propose(format!("init-{i}").into_bytes())?;
    sim.apply_act(a, acts);
    sim.settle(4);
  }
  for id in [a, b, c] {
    assert_eq!(sim.replica_map[&id].committed_slot(), Some(Slot(2)));
  }

  // Phase 1: Pre-catchup — D joins as learner, partitioned before catching up.
  sim.add_candidate(d);
  for id in [a, b, c] {
    let acts = sim.replica_map.get_mut(&id).unwrap().add_learner(d)?;
    sim.apply_act(id, acts);
  }
  sim.isolate(&[d], &[a, b, c]);
  assert_eq!(
    sim
      .replica_map
      .get_mut(&d)
      .unwrap()
      .propose(b"d-early".to_vec())
      .unwrap_err(),
    ConsensusErr::NotVoter(d)
  );
  assert_eq!(
    sim
      .replica_map
      .get_mut(&a)
      .unwrap()
      .propose_joint(vec![a, b, d])
      .unwrap_err(),
    ConsensusErr::CatchupIncomplete(d)
  );
  // Spoofed votes from uncaught-up D must yield 0 valid votes; ABC still decides slot 3 under partition & restarts.
  spoof_votes_from(&mut sim, d, &[a, b, c], Slot(3), 0);
  sim.isolate(&[c, d], &[a, b]);
  let (_, acts3) = sim
    .replica_map
    .get_mut(&a)
    .unwrap()
    .propose(b"pre-catchup-3".to_vec())?;
  sim.apply_act(a, acts3);
  sim.settle(6);
  assert_eq!(sim.replica_map[&a].committed_slot(), Some(Slot(3)));
  sim.restart(a);
  sim.restart(d);
  assert_eq!(sim.replica_map[&d].committed_slot(), None);
  assert!(!sim.replica_map[&d].is_voter(d));

  // Phase 2: Heal D (re-registering ephemeral learner on restarted A), let D catch up, then enter Joint.
  let learner_acts = sim.replica_map.get_mut(&a).unwrap().add_learner(d)?;
  sim.apply_act(a, learner_acts);
  sim.heal();
  sim.settle(8);
  assert_eq!(sim.replica_map[&d].committed_slot(), Some(Slot(3)));
  let joint_acts = sim
    .replica_map
    .get_mut(&a)
    .unwrap()
    .propose_joint(vec![a, b, d])?;
  sim.apply_act(a, joint_acts);
  sim.settle(8);
  let joint_slot = sim.replica_map[&a].committed_slot().unwrap();
  for id in [a, b, c, d] {
    assert!(
      matches!(
        sim.replica_map[&id].committed_cfg().phase,
        VoterPhase::Joint { .. }
      ),
      "node {id} did not commit Joint phase"
    );
  }

  // Mid-handoff partitions: {A, D} (only 1/3 ABC) and {B, C} (only 1/3 ABD) must both stall.
  sim.heal();
  sim.isolate(&[a, d], &[b, c]);
  let next_s = sim.replica_map[&a].next_commit_slot();
  let (_, ad_acts) = sim
    .replica_map
    .get_mut(&a)
    .unwrap()
    .propose(b"ad-stall".to_vec())?;
  let (_, bc_acts) = sim
    .replica_map
    .get_mut(&b)
    .unwrap()
    .propose(b"bc-stall".to_vec())?;
  sim.apply_act(a, ad_acts);
  sim.apply_act(b, bc_acts);
  sim.settle(8);
  assert_eq!(sim.replica_map[&a].committed_slot(), Some(joint_slot));
  assert_eq!(sim.replica_map[&b].committed_slot(), Some(joint_slot));
  // Restart B and D mid-handoff -> Joint config recovers cleanly.
  sim.restart(b);
  sim.restart(d);
  assert!(matches!(
    sim.replica_map[&b].committed_cfg().phase,
    VoterPhase::Joint { .. }
  ));
  assert!(matches!(
    sim.replica_map[&d].committed_cfg().phase,
    VoterPhase::Joint { .. }
  ));
  // Reconnect intersecting majority {A, B, D} (isolating C) -> decides next_s cleanly!
  sim.heal();
  sim.isolate(&[c], &[a, b, d]);
  sim.settle(10);
  assert!(sim.replica_map[&a].committed_slot().unwrap() >= next_s);
  assert_eq!(sim.decided_by_slot[&next_s].len(), 1);

  // Phase 3: Finalize ABD, then isolate & restart; verify exited C votes == 0 and ABD keeps deciding.
  let fin_acts = sim.replica_map.get_mut(&a).unwrap().propose_finalize()?;
  sim.apply_act(a, fin_acts);
  sim.settle(10);
  for id in [a, b, d] {
    assert_eq!(sim.replica_map[&id].member_li(), &[a, b, d]);
    assert_eq!(sim.replica_map[&id].quorum(), 2);
  }
  let post_slot = sim.replica_map[&a].next_commit_slot();
  let cur_epoch = sim.replica_map[&a].committed_cfg().cfg_epoch;
  // Exited C votes (across all epochs 0..=cur_epoch) must yield 0 valid votes and 0 decisions.
  for ep in 0..=cur_epoch {
    spoof_votes_from(&mut sim, c, &[a, b, d], post_slot, ep);
  }
  assert!(!sim.decided_by_slot.contains_key(&post_slot));
  // Crash & restart A, B, D; also verify wrong cluster [1, 2, 5] still rejected.
  sim.restart(a);
  sim.restart(b);
  sim.restart(d);
  assert_eq!(sim.replica_map[&a].member_li(), &[a, b, d]);
  assert_eq!(
    Replica::recover(cfg_for(a, &[a, b, NodeId(5)]), &sim.disk_map[&a], 99).unwrap_err(),
    ConsensusErr::MemberMismatch
  );
  // Majority {A, D} (with B partitioned) decides post_slot cleanly!
  sim.isolate(&[b, c], &[a, d]);
  let (_, post_acts) = sim
    .replica_map
    .get_mut(&a)
    .unwrap()
    .propose(b"abd-live".to_vec())?;
  sim.apply_act(a, post_acts);
  sim.settle(8);
  assert_eq!(sim.replica_map[&a].committed_slot(), Some(post_slot));
  assert_eq!(sim.replica_map[&d].committed_slot(), Some(post_slot));
  for set in sim.decided_by_slot.values() {
    assert!(set.len() <= 1);
  }
  OK
}

#[test]
fn if33_snapshot_install_across_reconfig_and_non_voter_invariance() -> Void {
  let (a, b, c, d) = (NodeId(1), NodeId(2), NodeId(3), NodeId(4));
  let mut sim = ReconfigSim::new(&[a, b, c]);
  for i in 0..2 {
    let (_, acts) = sim
      .replica_map
      .get_mut(&a)
      .unwrap()
      .propose(format!("s-{i}").into_bytes())?;
    sim.apply_act(a, acts);
    sim.settle(4);
  }

  // Ordinary non-voter learners never alter voting config, quorum, or epoch.
  let cfg_before = sim.replica_map[&a].committed_cfg().clone();
  for non_voter in [NodeId(50), NodeId(51)] {
    let acts = sim
      .replica_map
      .get_mut(&a)
      .unwrap()
      .add_learner(non_voter)?;
    sim.apply_act(a, acts);
    assert_eq!(sim.replica_map[&a].committed_cfg(), &cfg_before);
    assert_eq!(sim.replica_map[&a].quorum(), 2);
    assert_eq!(sim.replica_map[&a].member_li(), &[a, b, c]);
    spoof_votes_from(
      &mut sim,
      non_voter,
      &[a, b, c],
      Slot(2),
      cfg_before.cfg_epoch,
    );
    sim
      .replica_map
      .get_mut(&a)
      .unwrap()
      .remove_learner(non_voter)?;
  }

  // Full auto-finalized begin_reconfig ABC -> ABD, then compact through post-reconfig slot.
  sim.add_candidate(d);
  for id in [a, b, c] {
    let acts = sim.replica_map.get_mut(&id).unwrap().add_learner(d)?;
    sim.apply_act(id, acts);
  }
  sim.settle(6);
  let reconf_acts = sim
    .replica_map
    .get_mut(&a)
    .unwrap()
    .begin_reconfig(vec![a, b, d])?;
  sim.apply_act(a, reconf_acts);
  sim.settle(12);
  assert_eq!(sim.replica_map[&a].member_li(), &[a, b, d]);
  assert_eq!(sim.replica_map[&d].member_li(), &[a, b, d]);

  let snap_slot = sim.replica_map[&a].committed_slot().unwrap();
  let (snap, comp_act) = sim
    .replica_map
    .get_mut(&a)
    .unwrap()
    .compact_through(snap_slot, b"abd-ckpt".to_vec())?;
  sim.apply_act(a, vec![comp_act]);
  assert!(snap.verify());
  assert_eq!(
    snap.voter_cfg.as_ref().map(|vc| vc.voter_li()),
    Some(vec![a, b, d])
  );

  // Fresh lagging candidate E=5 learns ABD directly via InstallSnapshot + crash recovery.
  let e = NodeId(5);
  let mut rep_e = Replica::new_learner(cfg_for(e, &[a, b, c]))?;
  let inst_acts = rep_e.step(Input::InstallSnapshot(snap))?;
  let mut disk_e = Vec::new();
  for act in inst_acts {
    if let Action::Persist {
      id, mode, records, ..
    } = act
    {
      match mode {
        PersistMode::Append => disk_e.extend(records),
        PersistMode::Replace => disk_e = records,
      }
      let _ = rep_e.step(Input::Persisted(id))?;
    }
  }
  assert_eq!(rep_e.member_li(), &[a, b, d]);
  let rec_e = Replica::recover_learner(cfg_for(e, &[a, b, c]), &disk_e, 55)?;
  assert_eq!(rec_e.member_li(), &[a, b, d]);
  assert_eq!(rec_e.committed_slot(), Some(snap_slot));
  OK
}

fn has_config_persist(actions: &[Action]) -> bool {
  actions.iter().any(|act| {
    matches!(
      act,
      Action::Persist { records, .. }
        if records.iter().any(|rec| {
          matches!(
            rec,
            PersistRecord::Register { register, .. }
              if register
                .first
                .as_ref()
                .is_some_and(|p| quepaxa_io::ConfigCmd::is_config_payload(&p.payload))
                || register
                  .agg
                  .as_ref()
                  .is_some_and(|p| quepaxa_io::ConfigCmd::is_config_payload(&p.payload))
          )
        })
    )
  })
}

#[test]
fn if33_live_gate_slot_handoff_no_initial_commit_and_crash_restart() -> Void {
  let (a, b, c, d) = (NodeId(1), NodeId(2), NodeId(3), NodeId(4));

  // 1. Start reconfig at slot 4 while D lags, ABC commits slot 5, D heartbeat at 4 -> 0 Joint proposals;
  //    once D reaches slot 5 -> completes handoff to [a, b, d].
  let mut sim = ReconfigSim::new(&[a, b, c]);
  for i in 0..5 {
    let (_, acts) = sim
      .replica_map
      .get_mut(&a)
      .unwrap()
      .propose(format!("live-gate-{i}").into_bytes())?;
    sim.apply_act(a, acts);
    sim.settle(4);
  }
  assert_eq!(sim.replica_map[&a].committed_slot(), Some(Slot(4)));

  sim.add_candidate(d);
  for id in [a, b, c] {
    let acts = sim.replica_map.get_mut(&id).unwrap().add_learner(d)?;
    sim.apply_act(id, acts);
  }
  sim.isolate(&[d], &[a, b, c]);

  let reconf_acts = sim
    .replica_map
    .get_mut(&a)
    .unwrap()
    .begin_reconfig(vec![a, b, d])?;
  assert!(!has_config_persist(&reconf_acts));
  sim.apply_act(a, reconf_acts);

  // ABC commits slot 5 while D is still isolated.
  let (_, s5_acts) = sim
    .replica_map
    .get_mut(&a)
    .unwrap()
    .propose(b"slot-5-advances-gate".to_vec())?;
  sim.apply_act(a, s5_acts);
  sim.settle(6);
  assert_eq!(sim.replica_map[&a].committed_slot(), Some(Slot(5)));

  // D sends Heartbeat stuck at slot 4 -> live gate is 5, so 0 Joint proposals!
  let hb4 = Envelope {
    from: d,
    to: a,
    msg: Msg::Heartbeat {
      sender: d,
      committed_slot: Some(Slot(4)),
    },
  };
  let hb_acts = sim.replica_map.get_mut(&a).unwrap().step(Input::Msg(hb4))?;
  assert!(
    !has_config_persist(&hb_acts),
    "stale gate_slot 4 triggered premature Joint"
  );
  sim.apply_act(a, hb_acts);
  let tick_acts = sim.replica_map.get_mut(&a).unwrap().step(Input::Tick)?;
  assert!(
    !has_config_persist(&tick_acts),
    "tick triggered premature Joint with D at 4"
  );
  sim.apply_act(a, tick_acts);
  assert!(!sim.replica_map[&a].committed_cfg().is_joint());
  assert_eq!(sim.replica_map[&a].committed_cfg().cfg_epoch, 0);

  // Heal D so D catches up to slot 5 -> completes handoff cleanly.
  sim.heal();
  sim.settle(12);
  assert!(sim.replica_map[&d].committed_slot().unwrap() >= Slot(5));
  for id in [a, b, d] {
    assert_eq!(sim.replica_map[&id].member_li(), &[a, b, d]);
  }

  // 2. No initial commit (committed_slot == None): begin_reconfig waits until D is seen, then completes handoff.
  let mut empty_sim = ReconfigSim::new(&[a, b, c]);
  empty_sim.add_candidate(d);
  empty_sim.isolate(&[d], &[a, b, c]);
  let empty_reconf = empty_sim
    .replica_map
    .get_mut(&a)
    .unwrap()
    .begin_reconfig(vec![a, b, d])?;
  assert!(!has_config_persist(&empty_reconf));
  empty_sim.apply_act(a, empty_reconf);
  empty_sim.settle(4);
  assert_eq!(empty_sim.replica_map[&a].committed_cfg().cfg_epoch, 0);

  empty_sim.heal();
  empty_sim.settle(12);
  for id in [a, b, d] {
    assert_eq!(empty_sim.replica_map[&id].member_li(), &[a, b, d]);
  }

  // 3. Crash & restart during live-gate progression and Joint/Finalize handoff.
  let mut crash_sim = ReconfigSim::new(&[a, b, c]);
  for i in 0..5 {
    let (_, acts) = crash_sim
      .replica_map
      .get_mut(&a)
      .unwrap()
      .propose(format!("rst-gate-{i}").into_bytes())?;
    crash_sim.apply_act(a, acts);
    crash_sim.settle(4);
  }
  crash_sim.add_candidate(d);
  crash_sim.isolate(&[d], &[a, b, c]);
  let r_acts = crash_sim
    .replica_map
    .get_mut(&a)
    .unwrap()
    .begin_reconfig(vec![a, b, d])?;
  crash_sim.apply_act(a, r_acts);
  let (_, s5_acts2) = crash_sim
    .replica_map
    .get_mut(&a)
    .unwrap()
    .propose(b"slot-5-before-crash".to_vec())?;
  crash_sim.apply_act(a, s5_acts2);
  crash_sim.settle(6);
  assert_eq!(crash_sim.replica_map[&a].committed_slot(), Some(Slot(5)));

  // Crash & restart A and D before D reaches 5; re-initiate reconfig and verify D at 4 still triggers 0 Joint.
  crash_sim.restart(a);
  crash_sim.restart(d);
  assert_eq!(crash_sim.replica_map[&a].committed_slot(), Some(Slot(5)));
  let r2_acts = crash_sim
    .replica_map
    .get_mut(&a)
    .unwrap()
    .begin_reconfig(vec![a, b, d])?;
  assert!(!has_config_persist(&r2_acts));
  crash_sim.apply_act(a, r2_acts);
  let hb4_after_rst = Envelope {
    from: d,
    to: a,
    msg: Msg::Heartbeat {
      sender: d,
      committed_slot: Some(Slot(4)),
    },
  };
  let hb_rst_acts = crash_sim
    .replica_map
    .get_mut(&a)
    .unwrap()
    .step(Input::Msg(hb4_after_rst))?;
  assert!(!has_config_persist(&hb_rst_acts));
  crash_sim.apply_act(a, hb_rst_acts);
  assert_eq!(crash_sim.replica_map[&a].committed_cfg().cfg_epoch, 0);

  // Heal D so D reaches 5, let Joint commit, restart B and D mid-handoff, then complete Finalize.
  crash_sim.heal();
  crash_sim.settle(4);
  crash_sim.restart(b);
  crash_sim.restart(d);
  crash_sim.settle(12);
  for id in [a, b, d] {
    assert_eq!(crash_sim.replica_map[&id].member_li(), &[a, b, d]);
  }
  OK
}

#[test]
fn rv11_01_recover_replays_valid_config_over_large_data_and_rejects_invalid_config() -> Void {
  let (a, b, c, d) = (NodeId(1), NodeId(2), NodeId(3), NodeId(4));
  let cfg = cfg_for(a, &[a, b, c]);

  // Committed ordinary proposals (large payloads), one valid Joint config at slot 2,
  // and one decided-but-uncommitted bogus Finalize at slot 3 (>= durable_next_commit_slot).
  let valid_joint = ConfigCmd::Joint {
    cfg_epoch: 1,
    old_li: vec![a, b, c],
    new_li: vec![a, b, d],
  };
  let future_bogus = ConfigCmd::Finalize {
    cfg_epoch: 99,
    new_li: vec![d],
  };
  let base_records = vec![
    PersistRecord::Meta {
      member_li: vec![a, b, c],
      tick_now: 10,
      next_seq: 4,
      next_commit_slot: 3,
      snap_through: None,
      voter_cfg: None,
    },
    PersistRecord::Decided {
      slot: Slot(0),
      proposal: Proposal {
        priority: 0,
        key: ValueKey { origin: a, seq: 0 },
        payload: vec![0xAB; 16 * 1024],
      },
    },
    PersistRecord::Decided {
      slot: Slot(1),
      proposal: Proposal {
        priority: 0,
        key: ValueKey { origin: a, seq: 1 },
        payload: vec![0xCD; 16 * 1024],
      },
    },
    PersistRecord::Decided {
      slot: Slot(2),
      proposal: Proposal {
        priority: 0,
        key: ValueKey { origin: a, seq: 2 },
        payload: valid_joint.encode(),
      },
    },
    PersistRecord::Decided {
      slot: Slot(3),
      proposal: Proposal {
        priority: 0,
        key: ValueKey { origin: a, seq: 3 },
        payload: future_bogus.encode(),
      },
    },
  ];
  let rep = Replica::recover(cfg.clone(), &base_records, 10)?;
  assert_eq!(rep.committed_cfg().cfg_epoch, 1);
  assert_eq!(rep.committed_cfg().effective_slot, Slot(3));
  assert_eq!(rep.member_li(), &[a, b, c, d]);

  // A committed invalid config transition (Finalize directly from Single / skipped epoch)
  // below durable_next_commit_slot must fail closed rather than silently staying stale.
  let bad_records = vec![
    PersistRecord::Meta {
      member_li: vec![a, b, c],
      tick_now: 10,
      next_seq: 1,
      next_commit_slot: 1,
      snap_through: None,
      voter_cfg: None,
    },
    PersistRecord::Decided {
      slot: Slot(0),
      proposal: Proposal {
        priority: 0,
        key: ValueKey { origin: a, seq: 0 },
        payload: ConfigCmd::Finalize {
          cfg_epoch: 1,
          new_li: vec![a, b, d],
        }
        .encode(),
      },
    },
  ];
  let err = Replica::recover(cfg, &bad_records, 10).unwrap_err();
  assert_eq!(err, ConsensusErr::MemberMismatch);
  OK
}

#[test]
fn rv21_04_online_invalid_config_and_invalid_snap_cfg_fail_closed() -> Void {
  let (a, b, c, d) = (NodeId(1), NodeId(2), NodeId(3), NodeId(4));
  let mut rep = Replica::new(cfg_for(c, &[a, b, c]))?;

  // Propose 3 local slots; slots 0 and 1 will be overwritten by decided messages
  // while slot 2 (local_key2) stays unfinished in proposer_map.
  let (_, p0_acts) = rep.propose(b"p0".to_vec())?;
  let (_, p1_acts) = rep.propose(b"p1".to_vec())?;
  let (local_key2, p2_acts) = rep.propose(b"pending-slot-2".to_vec())?;

  let bad_cfg_payload = ConfigCmd::Finalize {
    cfg_epoch: 1,
    new_li: vec![a, b, d],
  }
  .encode();
  let dec0 = rep.step(Input::Msg(Envelope {
    from: a,
    to: c,
    msg: Msg::Decided {
      slot: Slot(0),
      proposal: Proposal {
        priority: LEADER_PRIORITY,
        key: ValueKey { origin: a, seq: 1 },
        payload: bad_cfg_payload,
      },
    },
  }))?;
  let dec1 = rep.step(Input::Msg(Envelope {
    from: a,
    to: c,
    msg: Msg::Decided {
      slot: Slot(1),
      proposal: Proposal {
        priority: LEADER_PRIORITY,
        key: ValueKey { origin: a, seq: 2 },
        payload: b"slot-1-after-bad-cfg".to_vec(),
      },
    },
  }))?;

  let mut pids = Vec::new();
  for act in p0_acts
    .into_iter()
    .chain(p1_acts)
    .chain(p2_acts)
    .chain(dec0)
    .chain(dec1)
  {
    if let Action::Persist { id, .. } = act {
      pids.push(id);
    }
  }
  assert!(!pids.is_empty());

  let mut emitted = Vec::new();
  for pid in pids {
    if !rep.is_fenced() {
      emitted.extend(rep.step(Input::Persisted(pid))?);
    }
  }

  assert!(rep.is_fenced());
  assert!(
    !emitted
      .iter()
      .any(|a| matches!(a, Action::ConfigChanged(_))),
    "invalid ConfigCmd must not emit Action::ConfigChanged"
  );
  assert!(
    !emitted
      .iter()
      .any(|a| matches!(a, Action::Commit { slot: Slot(1), .. })),
    "subsequent slot 1 must not commit after invalid ConfigCmd"
  );
  assert!(
    emitted.contains(&Action::Dropped {
      key: local_key2,
      slot: Some(Slot(2)),
      reason: DropReason::Fenced,
    }),
    "unfinished local proposal must receive DropReason::Fenced, got {emitted:?}"
  );

  // Invalid voter_cfg inside Snapshot must be rejected with zero SnapshotInstalled.
  let mut rep_snap = Replica::new(cfg_for(c, &[a, b, c]))?;
  let invalid_vc = quepaxa_io::VoterConfig {
    cfg_epoch: 1,
    effective_slot: Slot(5),
    phase: VoterPhase::Single {
      voter_li: vec![b, a], // unsorted / invalid
    },
  };
  let bad_snap = Snapshot::new_with_cfg(Slot(4), b"snap-state".to_vec(), invalid_vc);
  assert_eq!(
    rep_snap.step(Input::InstallSnapshot(bad_snap)).unwrap_err(),
    ConsensusErr::CorruptSnapshot
  );
  assert_eq!(rep_snap.snap_through(), None);
  OK
}
