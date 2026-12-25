use std::collections::{BTreeMap, BTreeSet, VecDeque};

use aok::{OK, Void};
use ihash::{HashMap, HashMapExt, HashSet, HashSetExt};
use memento_hash::NodeId;
use quepaxa_io::{
  Action, ConfigCmd, ConsensusCfg, ConsensusErr, Envelope, FIRST_STEP, Input, LEADER_PRIORITY, Msg,
  PersistMode, PersistRecord, Proposal, ProposerRole, Replica, Slot, Snapshot, Summary, ValueKey,
  VoterConfig, VoterPhase,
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
                .is_some_and(|p| ConfigCmd::is_config_payload(&p.payload))
                || register
                  .agg
                  .as_ref()
                  .is_some_and(|p| ConfigCmd::is_config_payload(&p.payload))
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
fn rl4_01_checkpoint_before_reconfig_recovers_higher_wal_epochs_and_rejects_tampered_meta() -> Void
{
  let (a, b, c, d) = (NodeId(1), NodeId(2), NodeId(3), NodeId(4));

  // 1. Compact checkpoint at epoch 0 (through Slot(1)), then commit Joint (epoch=1) and Finalize (epoch=2) to WAL.
  let mut sim = ReconfigSim::new(&[a, b, c]);
  for i in 0..3 {
    let (_, acts) = sim
      .replica_map
      .get_mut(&a)
      .unwrap()
      .propose(format!("ckpt-ep0-{i}").into_bytes())?;
    sim.apply_act(a, acts);
    sim.settle(4);
  }
  assert_eq!(sim.replica_map[&a].committed_slot(), Some(Slot(2)));
  let (snap0, comp0) = sim
    .replica_map
    .get_mut(&a)
    .unwrap()
    .compact_through(Slot(1), b"state-at-1".to_vec())?;
  assert_eq!(snap0.voter_cfg.as_ref().map(|v| v.cfg_epoch), Some(0));
  sim.apply_act(a, vec![comp0]);

  sim.add_candidate(d);
  let inst_acts = sim
    .replica_map
    .get_mut(&d)
    .unwrap()
    .step(Input::InstallSnapshot(snap0))?;
  sim.apply_act(d, inst_acts);
  sim.settle(4);
  let acts = sim
    .replica_map
    .get_mut(&a)
    .unwrap()
    .begin_reconfig(vec![a, b, d])?;
  sim.apply_act(a, acts);
  sim.settle(12);
  assert_eq!(sim.replica_map[&a].committed_cfg().cfg_epoch, 2);
  assert_eq!(sim.replica_map[&a].member_li(), &[a, b, d]);

  // Restart replica A from disk (Meta has voter_cfg epoch=0 while WAL committed epoch=1, epoch=2).
  sim.restart(a);
  let rec_a = &sim.replica_map[&a];
  assert_eq!(rec_a.committed_cfg().cfg_epoch, 2);
  assert_eq!(rec_a.member_li(), &[a, b, d]);
  assert_eq!(rec_a.config_at(Slot(0)).cfg_epoch, 0);
  assert_eq!(rec_a.config_at(Slot(0)).voter_li(), vec![a, b, c]);

  // 2. Snapshot(through=2, voter_cfg=epoch=1) followed by committed Finalize(epoch=2) at Slot(4).
  let cfg_ep1 = VoterConfig {
    cfg_epoch: 1,
    effective_slot: Slot(2),
    phase: VoterPhase::Joint {
      old_li: vec![a, b, c],
      new_li: vec![a, b, d],
    },
  };
  let fin_prop = Proposal {
    priority: 0,
    key: ValueKey { origin: a, seq: 9 },
    payload: ConfigCmd::Finalize {
      cfg_epoch: 2,
      new_li: vec![a, b, d],
    }
    .encode(),
  };
  let snap1 = Snapshot::new_with_cfg(Slot(2), b"snap-ep1".to_vec(), cfg_ep1.clone());
  let mut records_ep1_then_fin = vec![
    PersistRecord::Meta {
      member_li: vec![a, b, c],
      tick_now: 10,
      next_seq: 10,
      next_commit_slot: 3,
      snap_through: Some(Slot(2)),
      voter_cfg: Some(cfg_ep1.clone()),
    },
    PersistRecord::Snapshot(snap1),
    PersistRecord::Decided {
      slot: Slot(3),
      proposal: Proposal {
        priority: 0,
        key: ValueKey { origin: a, seq: 8 },
        payload: b"normal-slot-3".to_vec(),
      },
    },
    PersistRecord::Decided {
      slot: Slot(4),
      proposal: fin_prop,
    },
    PersistRecord::CommitFrontier {
      next_commit_slot: 5,
    },
  ];
  let recovered = Replica::recover(cfg_for(a, &[a, b, c]), &records_ep1_then_fin, 20)?;
  assert_eq!(recovered.committed_cfg().cfg_epoch, 2);
  assert_eq!(recovered.member_li(), &[a, b, d]);
  assert_eq!(recovered.config_at(Slot(4)).cfg_epoch, 1);
  assert_eq!(recovered.config_at(Slot(5)).cfg_epoch, 2);

  // 3. Negative controls: tampered Meta voter_cfg still fails with MemberMismatch.
  // 3a) Equal epoch mismatch (`cfg_epoch == 2`, wrong voter list)
  let bad_equal_cfg = VoterConfig {
    cfg_epoch: 2,
    effective_slot: Slot(5),
    phase: VoterPhase::Single {
      voter_li: vec![a, b, c],
    },
  };
  let mut bad_equal_records = records_ep1_then_fin.clone();
  if let PersistRecord::Meta { voter_cfg, .. } = &mut bad_equal_records[0] {
    *voter_cfg = Some(bad_equal_cfg);
  }
  assert!(matches!(
    Replica::recover(cfg_for(a, &[a, b, c]), &bad_equal_records, 20),
    Err(ConsensusErr::MemberMismatch)
  ));

  // 3b) Lower epoch contradiction (`cfg_epoch == 1`, effective_slot differs from cfg_history)
  let bad_hist_cfg = VoterConfig {
    cfg_epoch: 1,
    effective_slot: Slot(1),
    ..cfg_ep1
  };
  if let PersistRecord::Meta { voter_cfg, .. } = &mut records_ep1_then_fin[0] {
    *voter_cfg = Some(bad_hist_cfg);
  }
  assert!(matches!(
    Replica::recover(cfg_for(a, &[a, b, c]), &records_ep1_then_fin, 20),
    Err(ConsensusErr::MemberMismatch)
  ));
  OK
}

#[test]
fn rl4_03_record_req_advances_known_slot_preserving_fast_path_and_occupied_role_guard() -> Void {
  let (l, n2, n3) = (NodeId(1), NodeId(2), NodeId(3));
  let mut sim = ReconfigSim::new(&[l, n2, n3]);

  // N2 sends RecordReq at Slot(0) and Slot(1) to preferred leader L=1 (uncommitted).
  for slot_idx in 0_u64..=1 {
    let env = Envelope {
      from: n2,
      to: l,
      msg: Msg::RecordReq {
        slot: Slot(slot_idx),
        step: FIRST_STEP,
        cfg_epoch: 0,
        proposal: Proposal {
          priority: 10,
          key: ValueKey {
            origin: n2,
            seq: slot_idx,
          },
          payload: format!("n2-slot-{slot_idx}").into_bytes(),
        },
      },
    };
    let acts = sim.replica_map.get_mut(&l).unwrap().step(Input::Msg(env))?;
    sim.apply_act(l, acts);
  }

  let rep_l = &sim.replica_map[&l];
  assert_eq!(rep_l.next_open_slot_hint(), Slot(2));
  assert_eq!(
    rep_l.slot_proposer_role(Slot(0), rep_l.config_at(Slot(0))),
    ProposerRole::Follower
  );
  assert_eq!(
    rep_l.proposer_role_for_slot(Slot(1)),
    ProposerRole::Follower
  );
  assert_eq!(rep_l.proposer_role_for_slot(Slot(2)), ProposerRole::Leader);

  // Leader proposes -> skips occupied Slot(0)/Slot(1), allocates Slot(2), completes on round-1 fast path.
  assert_eq!(rep_l.fast_path_count(), 0);
  let (leader_key, prop_acts) = sim
    .replica_map
    .get_mut(&l)
    .unwrap()
    .propose(b"leader-fast-slot-2".to_vec())?;
  sim.apply_act(l, prop_acts);
  sim.settle(4);

  let rep_l_after = &sim.replica_map[&l];
  assert!(rep_l_after.fast_path_count() >= 1);
  let decided_s2 = sim.disk_map[&l].iter().find_map(|rec| match rec {
    PersistRecord::Decided { slot, proposal } if *slot == Slot(2) => Some(proposal.key),
    _ => None,
  });
  assert_eq!(
    decided_s2,
    Some(leader_key),
    "leader proposal must decide in Slot(2) without colliding on Slot(0..=1)"
  );
  assert!(!sim.disk_map[&l].iter().any(|rec| matches!(
    rec,
    PersistRecord::Decided { slot, .. } if *slot == Slot(0) || *slot == Slot(1)
  )));
  OK
}
