#[path = "common/reconfig_sim.rs"]
mod common;

use std::collections::BTreeSet;

use aok::{OK, Void};
use common::{ReconfigSim, cfg_for};
use memento_hash::NodeId;
use quepaxa_io::{
  Action, ConfigCmd, Envelope, FIRST_STEP, Input, LEADER_PRIORITY, Msg, PersistMode, PersistRecord,
  Proposal, Replica, Slot, Summary, ValueKey,
};

#[ctor::ctor(unsafe)]
fn _log_init() {
  log_init::init();
}

fn seed_three_slots(sim: &mut ReconfigSim, leader: NodeId) -> Void {
  for i in 0..3 {
    let (_, acts) = sim
      .replica_map
      .get_mut(&leader)
      .unwrap()
      .propose(format!("seed-{i}").into_bytes())?;
    sim.apply_act(leader, acts);
    sim.settle(4);
  }
  OK
}

fn drain_holding_decided(
  sim: &mut ReconfigSim,
  hold_from: Slot,
  held_decided: &mut Vec<Envelope>,
  stop_node: NodeId,
  stop_slot: Slot,
) -> Void {
  let mut budget = 2_000_usize;
  while let Some(env) = sim.queue.pop_front() {
    if budget == 0 {
      break;
    }
    budget -= 1;
    if sim.blocked.contains(&(env.from, env.to)) {
      continue;
    }
    if matches!(&env.msg, Msg::Decided { slot, .. } if *slot >= hold_from) {
      held_decided.push(env);
      continue;
    }
    let to = env.to;
    let acts = sim
      .replica_map
      .get_mut(&to)
      .unwrap()
      .step(Input::Msg(env))?;
    sim.apply_act(to, acts);
    if sim.replica_map[&stop_node].committed_slot() >= Some(stop_slot) {
      break;
    }
  }
  OK
}

fn run_ar21_01_counterexample1(use_higher_slot_reject: bool) -> Void {
  let (a, b, c, d, e, f) = (
    NodeId(1),
    NodeId(2),
    NodeId(3),
    NodeId(4),
    NodeId(5),
    NodeId(6),
  );
  let mut sim = ReconfigSim::new(&[a, b, c, d, e]);
  sim.add_candidate(f);
  for id in [a, b, c, d, e] {
    let acts = sim.replica_map.get_mut(&id).unwrap().add_learner(f)?;
    sim.apply_act(id, acts);
  }
  seed_three_slots(&mut sim, a)?;
  assert_eq!(sim.replica_map[&f].committed_slot(), Some(Slot(2)));

  // Partition {A, B, F} from {C, D, E}. C proposes v1 at Slot(3) and decides at step = 6,
  // holding Msg::Decided(3, v1) back from D and E so they retain register[3] = (step=6, prev_agg=v1).
  sim.isolate(&[a, b, f], &[c, d, e]);
  let mut held_decided_s3 = Vec::new();
  let (_, c3) = sim
    .replica_map
    .get_mut(&c)
    .unwrap()
    .propose(b"v1-slot-3".to_vec())?;
  sim.apply_act(c, c3);
  drain_holding_decided(&mut sim, Slot(3), &mut held_decided_s3, c, Slot(3))?;
  assert_eq!(sim.replica_map[&c].committed_slot(), Some(Slot(3)));
  assert_eq!(sim.replica_map[&d].committed_slot(), Some(Slot(2)));
  assert_eq!(sim.replica_map[&e].committed_slot(), Some(Slot(2)));
  assert!(sim.disk_map[&d].iter().any(|r| matches!(
    r,
    PersistRecord::Register { slot: Slot(3), register }
      if register.step == 6
        && register.prev_agg.as_ref().is_some_and(|p| p.payload == b"v1-slot-3")
  )));

  // C advances Slot(4) with v2 while D and E still lack Decided(3, v1).
  let (_, c4) = sim
    .replica_map
    .get_mut(&c)
    .unwrap()
    .propose(b"v2-slot-4".to_vec())?;
  sim.apply_act(c, c4);
  drain_holding_decided(&mut sim, Slot(3), &mut held_decided_s3, c, Slot(4))?;
  // Clear queued Decided(3, v1) before delivering v2-slot-4 / HigherSlotReject(3, 4).
  sim
    .queue
    .retain(|env| !matches!(&env.msg, Msg::Decided { slot: Slot(3), .. }));

  // Unaware B proposes Joint at Slot(3).
  let b_joint = sim
    .replica_map
    .get_mut(&b)
    .unwrap()
    .propose_joint(vec![a, b, c, d, f])?;
  sim.apply_act(b, b_joint);
  assert!(sim.disk_map[&b].iter().any(|r| matches!(
    r,
    PersistRecord::Register { slot: Slot(3), register } if register.contains_config()
  )));

  if use_higher_slot_reject {
    // Variant B: Isolate C so B cannot learn Decided(3, v1) from C; D sends HigherSlotReject(3, 4, 0) to B.
    sim.heal();
    sim.isolate(&[c], &[a, b, d, e, f]);
    let joint_to_d = Envelope {
      from: b,
      to: d,
      msg: Msg::RecordReq {
        slot: Slot(3),
        step: FIRST_STEP,
        cfg_epoch: 0,
        proposal: Proposal {
          priority: 100,
          key: ValueKey { origin: b, seq: 99 },
          payload: ConfigCmd::Joint {
            cfg_epoch: 1,
            old_li: vec![a, b, c, d, e],
            new_li: vec![a, b, c, d, f],
          }
          .encode(),
        },
      },
    };
    let d_rej = sim
      .replica_map
      .get_mut(&d)
      .unwrap()
      .step(Input::Msg(joint_to_d))?;
    assert!(d_rej.iter().any(|act| matches!(
      act,
      Action::Send(Envelope {
        to,
        msg: Msg::HigherSlotReject {
          rejected_slot: Slot(3),
          higher_slot: Slot(4),
          cfg_epoch: 0,
        },
        ..
      }) if *to == b
    )));
    sim.apply_act(d, d_rej);
  } else {
    // Variant A: Deliver Decided(4, v2) to B while delaying Decided(3, v1), then isolate C and heal {A,B,D,E}.
    let dec4_env = Envelope {
      from: c,
      to: b,
      msg: Msg::Decided {
        slot: Slot(4),
        proposal: Proposal {
          priority: LEADER_PRIORITY,
          key: ValueKey { origin: c, seq: 2 },
          payload: b"v2-slot-4".to_vec(),
        },
      },
    };
    let b_acts = sim
      .replica_map
      .get_mut(&b)
      .unwrap()
      .step(Input::Msg(dec4_env))?;
    sim.apply_act(b, b_acts);
    sim.heal();
    sim.isolate(&[c], &[a, b, d, e, f]);
  }

  sim.settle(16);
  // Even before C reconnects, {A, B, D, E} must decide Slot(3) = v1 (never NOOP Skip) with 0 fences.
  for id in [a, b, d, e] {
    assert!(!sim.replica_map[&id].is_fenced());
    assert!(
      sim.replica_map[&id].committed_slot().unwrap() >= Slot(4),
      "node {id} stalled at {:?}",
      sim.replica_map[&id].committed_slot()
    );
  }
  sim.heal();
  sim.queue.extend(held_decided_s3);
  sim.settle(8);
  assert_eq!(
    sim.decided_by_slot[&Slot(3)],
    BTreeSet::from([b"v1-slot-3".to_vec()])
  );
  assert_eq!(
    sim.decided_by_slot[&Slot(4)],
    BTreeSet::from([b"v2-slot-4".to_vec()])
  );
  for id in [a, b, c, d, e] {
    assert!(!sim.replica_map[&id].is_fenced());
    assert!(sim.replica_map[&id].committed_slot().unwrap() >= Slot(4));
  }
  OK
}

#[test]
fn ar21_01_counterexample1_decided_higher_slot_and_reject_preserve_v1() -> Void {
  run_ar21_01_counterexample1(false)?;
  run_ar21_01_counterexample1(true)?;
  OK
}

#[test]
fn ar21_01_counterexample2_joint_not_split_brained_by_higher_slot_reject() -> Void {
  let (a, b, c, d, e, f) = (
    NodeId(1),
    NodeId(2),
    NodeId(3),
    NodeId(4),
    NodeId(5),
    NodeId(6),
  );
  let mut sim = ReconfigSim::new(&[a, b, c, d, e]);
  sim.add_candidate(f);
  for id in [a, b, c, d, e] {
    let acts = sim.replica_map.get_mut(&id).unwrap().add_learner(f)?;
    sim.apply_act(id, acts);
  }
  seed_three_slots(&mut sim, a)?;
  assert_eq!(sim.replica_map[&f].committed_slot(), Some(Slot(2)));

  // Isolate {B, E} from {A, C, D}. C decides Joint at Slot(3) via {A, C, D},
  // holding Msg::Decided(3, Joint) back from A and D.
  sim.isolate(&[b, e], &[a, c, d, f]);
  let mut held_decided_s3 = Vec::new();
  let c_joint = sim
    .replica_map
    .get_mut(&c)
    .unwrap()
    .propose_joint(vec![a, b, c, d, f])?;
  sim.apply_act(c, c_joint);
  drain_holding_decided(&mut sim, Slot(3), &mut held_decided_s3, c, Slot(3))?;
  assert_eq!(sim.replica_map[&c].committed_slot(), Some(Slot(3)));
  assert_eq!(sim.replica_map[&c].committed_cfg().cfg_epoch, 1);
  assert_eq!(sim.replica_map[&d].committed_slot(), Some(Slot(2)));

  // B holds uncommitted register[4] = v2 and sends HigherSlotReject(3, 4, 0) to A.
  let b_s4 = sim
    .replica_map
    .get_mut(&b)
    .unwrap()
    .step(Input::Msg(Envelope {
      from: e,
      to: b,
      msg: Msg::RecordReq {
        slot: Slot(4),
        step: FIRST_STEP,
        cfg_epoch: 0,
        proposal: Proposal {
          priority: 88,
          key: ValueKey { origin: e, seq: 77 },
          payload: b"v2-uncommitted".to_vec(),
        },
      },
    }))?;
  sim.apply_act(b, b_s4);

  // Also test A holding an un-decided local Joint proposer at Slot(3) when HigherSlotReject(3, 4) arrives.
  let _ = sim
    .replica_map
    .get_mut(&a)
    .unwrap()
    .propose_joint(vec![a, b, c, d, f]);
  sim.heal();
  sim.isolate(&[c], &[a, b, d, e, f]);
  let rej_acts = sim
    .replica_map
    .get_mut(&a)
    .unwrap()
    .step(Input::Msg(Envelope {
      from: b,
      to: a,
      msg: Msg::HigherSlotReject {
        rejected_slot: Slot(3),
        higher_slot: Slot(4),
        cfg_epoch: 0,
      },
    }))?;
  sim.apply_act(a, rej_acts);

  sim.settle(16);
  sim.heal();
  sim.queue.extend(held_decided_s3);
  sim.settle(10);

  let joint_payload = ConfigCmd::Joint {
    cfg_epoch: 1,
    old_li: vec![a, b, c, d, e],
    new_li: vec![a, b, c, d, f],
  }
  .encode();
  assert!(
    !sim.decided_by_slot.contains_key(&Slot(3)),
    "Slot(3) must not emit Skip or app Commit when Joint won"
  );
  for id in [a, b, c, d, e] {
    assert!(!sim.replica_map[&id].is_fenced());
    assert!(sim.replica_map[&id].committed_cfg().cfg_epoch >= 1);
    assert!(sim.disk_map[&id].iter().any(|r| matches!(
      r,
      PersistRecord::Decided { slot: Slot(3), proposal } if proposal.payload == joint_payload
    )));
  }
  OK
}

#[test]
fn ar21_01_unpersisted_abort_window_drives_gap_after_persisted_without_oscillation() -> Void {
  let (a, b, c) = (NodeId(1), NodeId(2), NodeId(3));
  let mut sim = ReconfigSim::new(&[a, b, c]);
  sim.isolate(&[c], &[a, b]);

  // B holds uncommitted Slot(1) = v2.
  let b_s1 = sim
    .replica_map
    .get_mut(&b)
    .unwrap()
    .step(Input::Msg(Envelope {
      from: c,
      to: b,
      msg: Msg::RecordReq {
        slot: Slot(1),
        step: FIRST_STEP,
        cfg_epoch: 0,
        proposal: Proposal {
          priority: 55,
          key: ValueKey { origin: c, seq: 11 },
          payload: b"v2-after-unpersisted".to_vec(),
        },
      },
    }))?;
  sim.apply_act(b, b_s1);

  // A initiates begin_reconfig([a, b]) at Slot(0), holding A's Persist un-acked (unpersisted_slots[0]).
  let a_reconf = sim
    .replica_map
    .get_mut(&a)
    .unwrap()
    .begin_reconfig(vec![a, b])?;
  let mut a_pids = Vec::new();
  for act in a_reconf {
    if let Action::Persist {
      id, mode, records, ..
    } = act
    {
      if matches!(mode, PersistMode::Append) {
        sim.disk_map.get_mut(&a).unwrap().extend(records);
      }
      a_pids.push(id);
    }
  }
  assert!(!a_pids.is_empty());

  // HigherSlotReject(0, 1, 0) arrives on A while Slot(0) is still in unpersisted_slots.
  let rej_acts = sim
    .replica_map
    .get_mut(&a)
    .unwrap()
    .step(Input::Msg(Envelope {
      from: b,
      to: a,
      msg: Msg::HigherSlotReject {
        rejected_slot: Slot(0),
        higher_slot: Slot(1),
        cfg_epoch: 0,
      },
    }))?;
  assert!(
    !rej_acts
      .iter()
      .any(|act| matches!(act, Action::Persist { .. })),
    "unpersisted Slot(0) must defer gap drive until Persisted"
  );
  sim.apply_act(a, rej_acts);

  // Ack A's pending Persist: must immediately emit NOOP RecordReq(0, 4) without oscillating back to Joint.
  let mut post_persist = Vec::new();
  for pid in a_pids {
    post_persist.extend(
      sim
        .replica_map
        .get_mut(&a)
        .unwrap()
        .step(Input::Persisted(pid))?,
    );
  }
  let emitted_noop_req = post_persist.iter().any(|act| {
    matches!(
      act,
      Action::Persist { then, .. }
        if then.iter().any(|env| matches!(
          &env.msg,
          Msg::RecordReq { slot: Slot(0), step: FIRST_STEP, proposal, .. }
            if ConfigCmd::is_noop_payload(&proposal.payload)
        ))
    )
  });
  assert!(
    emitted_noop_req,
    "Input::Persisted must resume deferred NOOP gap drive, got {post_persist:?}"
  );
  sim.apply_act(a, post_persist);

  sim.settle(20);
  assert_eq!(
    sim.decided_by_slot[&Slot(0)],
    BTreeSet::from([ConfigCmd::encode_noop()])
  );
  assert_eq!(
    sim.decided_by_slot[&Slot(1)],
    BTreeSet::from([b"v2-after-unpersisted".to_vec()])
  );
  for id in [a, b] {
    assert!(!sim.replica_map[&id].is_fenced());
    assert_eq!(sim.replica_map[&id].committed_cfg().cfg_epoch, 2);
    assert_eq!(sim.replica_map[&id].member_li(), &[a, b]);
    sim.restart(id);
    assert_eq!(sim.replica_map[&id].committed_cfg().cfg_epoch, 2);
    assert_eq!(sim.replica_map[&id].member_li(), &[a, b]);
  }
  OK
}

#[test]
fn ar21_02_stale_record_reply_ignored_without_aborting_proposer_or_reject() -> Void {
  let (a, b, c, d) = (NodeId(1), NodeId(2), NodeId(3), NodeId(4));
  let mut rep = Replica::new(cfg_for(b, &[a, b, c]))?;

  // Start non-config proposal at Slot(0) first, then populate Slot(1) so has_slot_above(Slot(0)) is true.
  let (_own_key, p0_acts) = rep.propose(b"app-op-0".to_vec())?;
  for act in p0_acts {
    if let Action::Persist { id, .. } = act {
      let _ = rep.step(Input::Persisted(id))?;
    }
  }
  let dec1 = rep.step(Input::Msg(Envelope {
    from: a,
    to: b,
    msg: Msg::Decided {
      slot: Slot(1),
      proposal: Proposal {
        priority: LEADER_PRIORITY,
        key: ValueKey { origin: a, seq: 1 },
        payload: b"slot1-above".to_vec(),
      },
    },
  }))?;
  for act in dec1 {
    if let Action::Persist { id, .. } = act {
      let _ = rep.step(Input::Persisted(id))?;
    }
  }
  let foreign = Proposal {
    priority: LEADER_PRIORITY - 2,
    key: ValueKey { origin: c, seq: 2 },
    payload: b"contender-op".to_vec(),
  };
  let alt = Proposal {
    priority: LEADER_PRIORITY - 1,
    key: ValueKey { origin: a, seq: 3 },
    payload: b"alt-op".to_vec(),
  };
  let step_inputs = [
    (4_u32, foreign.clone(), None),
    (5_u32, foreign.clone(), Some(foreign.clone())),
    (6_u32, foreign.clone(), Some(alt.clone())),
    (7_u32, foreign, Some(alt.clone())),
  ];
  for (s, first, prev_agg) in step_inputs {
    let acts = rep.step(Input::Msg(Envelope {
      from: a,
      to: b,
      msg: Msg::RecordReply {
        slot: Slot(0),
        req_step: s,
        cfg_epoch: 0,
        summary: Summary {
          step: s,
          first: Some(first),
          prev_agg,
        },
      },
    }))?;
    for act in acts {
      if let Action::Persist { id, .. } = act {
        let _ = rep.step(Input::Persisted(id))?;
      }
    }
  }
  assert_eq!(rep.committed_slot(), None);

  // Deliver stale RecordReply(req_step=4, step=4, first=Joint) while proposer is at step 8.
  let joint_prop = Proposal {
    priority: LEADER_PRIORITY,
    key: ValueKey { origin: a, seq: 9 },
    payload: ConfigCmd::Joint {
      cfg_epoch: 1,
      old_li: vec![a, b, c],
      new_li: vec![a, b, d],
    }
    .encode(),
  };
  let stale_acts = rep.step(Input::Msg(Envelope {
    from: a,
    to: b,
    msg: Msg::RecordReply {
      slot: Slot(0),
      req_step: FIRST_STEP,
      cfg_epoch: 0,
      summary: Summary {
        step: FIRST_STEP,
        first: Some(joint_prop),
        prev_agg: None,
      },
    },
  }))?;
  assert!(
    stale_acts.is_empty(),
    "stale step-4 RecordReply at step 8 must emit zero actions, got {stale_acts:?}"
  );

  // Also verify step-8 proposer is intact by completing step 8 -> 9 -> 10 to Commit.
  let mut committed = Vec::new();
  let alt_low = Proposal { priority: 0, ..alt };
  for (s, prev_agg) in [
    (8_u32, None),
    (9_u32, Some(alt_low.clone())),
    (10_u32, Some(alt_low.clone())),
  ] {
    let acts = rep.step(Input::Msg(Envelope {
      from: a,
      to: b,
      msg: Msg::RecordReply {
        slot: Slot(0),
        req_step: s,
        cfg_epoch: 0,
        summary: Summary {
          step: s,
          first: Some(alt_low.clone()),
          prev_agg,
        },
      },
    }))?;
    let mut pids = Vec::new();
    for act in acts {
      if let Action::Persist { id, .. } = act {
        pids.push(id);
      }
    }
    for pid in pids {
      committed.extend(rep.step(Input::Persisted(pid))?);
    }
  }
  assert!(
    committed.iter().any(|act| matches!(
      act,
      Action::Commit { slot: Slot(0), payload, .. } if payload == b"alt-op"
    )),
    "proposer at step 8 must remain intact and commit Slot(0), got {committed:?}"
  );
  OK
}

#[test]
fn ar21_03_ctrl_frame_validation_and_const_noop() -> Void {
  let (a, b, c) = (NodeId(1), NodeId(2), NodeId(3));
  let noop = ConfigCmd::encode_noop();
  assert!(ConfigCmd::is_noop_payload(&noop));
  assert!(ConfigCmd::is_reserved_payload(&noop));
  assert!(!ConfigCmd::is_config_payload(&noop));

  let joint = ConfigCmd::Joint {
    cfg_epoch: 1,
    old_li: vec![a, b],
    new_li: vec![a, b, c],
  }
  .encode();
  assert!(ConfigCmd::is_config_payload(&joint));
  assert!(ConfigCmd::is_reserved_payload(&joint));
  assert!(!ConfigCmd::is_noop_payload(&joint));

  let mut tampered = noop.clone();
  tampered[0] ^= 0x01;
  assert!(!ConfigCmd::is_noop_payload(&tampered));
  assert!(!ConfigCmd::is_reserved_payload(&tampered));

  let mut bad_kind = b"\0QPXCFG1\x7f00000000".to_vec();
  let crc = quepaxa_io::crc32(&bad_kind);
  bad_kind.extend_from_slice(&crc.to_le_bytes());
  assert!(!ConfigCmd::is_reserved_payload(&bad_kind));
  assert!(!ConfigCmd::is_reserved_payload(b"normal-app-payload"));
  OK
}
