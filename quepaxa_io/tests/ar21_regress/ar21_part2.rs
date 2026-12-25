use std::collections::BTreeSet;

use aok::{OK, Void};
use memento_hash::NodeId;
use quepaxa_io::{
  Action, ConfigCmd, Envelope, FIRST_STEP, Input, LEADER_PRIORITY, Msg, PersistId, PersistMode,
  Proposal, Replica, Slot, Snapshot, Summary, ValueKey,
};

use super::{
  ack::{ack_all, all_envelopes},
  common::{ReconfigSim, cfg_for},
};

fn first_pid(acts: &[Action]) -> PersistId {
  acts
    .iter()
    .find_map(|act| match act {
      Action::Persist { id, .. } => Some(*id),
      _ => None,
    })
    .unwrap()
}

fn step_decided(
  rep: &mut Replica,
  from: NodeId,
  to: NodeId,
  slot: Slot,
  seq: u64,
  payload: &[u8],
) -> Void {
  let acts = rep.step(Input::Msg(Envelope {
    from,
    to,
    msg: Msg::Decided {
      slot,
      proposal: Proposal {
        priority: LEADER_PRIORITY,
        key: ValueKey { origin: from, seq },
        payload: payload.to_vec(),
      },
    },
  }))?;
  let _ = ack_all(rep, acts, &mut Vec::new());
  OK
}

pub fn has_slot_req(acts: &[Action], slot: Slot, cfg_only: bool) -> bool {
  all_envelopes(acts).into_iter().any(|env| {
    matches!(
      &env.msg,
      Msg::RecordReq { slot: s, proposal, .. }
        if *s == slot
          && if cfg_only {
            ConfigCmd::is_config_payload(&proposal.payload)
          } else {
            ConfigCmd::is_noop_payload(&proposal.payload)
          }
    )
  })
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
  assert!(
    has_slot_req(&post_persist, Slot(0), false),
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
  let _ = ack_all(&mut rep, p0_acts, &mut Vec::new());
  step_decided(&mut rep, a, b, Slot(1), 1, b"slot1-above")?;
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
    let _ = ack_all(&mut rep, acts, &mut Vec::new());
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
    committed.extend(ack_all(&mut rep, acts, &mut Vec::new()));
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
  assert_eq!(noop.len(), 13);
  assert_eq!(&noop[..8], b"\0QPXCFG1");
  assert_eq!(noop[8], 3);
  assert_eq!(&noop[9..13], &quepaxa_io::crc32(&noop[..9]).to_le_bytes());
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

  let finalize = ConfigCmd::Finalize {
    cfg_epoch: 2,
    new_li: vec![a, b, c],
  }
  .encode();
  assert!(ConfigCmd::is_config_payload(&finalize));
  assert!(ConfigCmd::is_reserved_payload(&finalize));

  let mut dup_members = b"\0QPXCFG1\x02".to_vec();
  dup_members.extend_from_slice(&2_u64.to_le_bytes());
  dup_members.extend_from_slice(&2_u16.to_le_bytes());
  dup_members.extend_from_slice(&a.0.to_le_bytes());
  dup_members.extend_from_slice(&a.0.to_le_bytes());
  let dup_crc = quepaxa_io::crc32(&dup_members);
  dup_members.extend_from_slice(&dup_crc.to_le_bytes());
  assert!(!ConfigCmd::is_config_payload(&dup_members));
  assert!(!ConfigCmd::is_reserved_payload(&dup_members));

  let mut trailing = finalize;
  trailing.truncate(trailing.len() - 4);
  trailing.push(0);
  let trailing_crc = quepaxa_io::crc32(&trailing);
  trailing.extend_from_slice(&trailing_crc.to_le_bytes());
  assert!(!ConfigCmd::is_config_payload(&trailing));
  assert!(!ConfigCmd::is_reserved_payload(&trailing));

  let mut tampered = noop;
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

#[test]
fn ar31_03_step_persisted_with_accounts_cleared_gap_and_drain_before_reconfig() -> Void {
  let (a, b, c, d) = (NodeId(1), NodeId(2), NodeId(3), NodeId(4));

  // 1. Deferred gap drive runs during `step_persisted_with` on `cleared_slots` without oscillation.
  let mut rep = Replica::new(cfg_for(a, &[a, b, c]))?;
  let pid_joint = first_pid(&rep.begin_reconfig(vec![a, b])?);
  let rej_acts = rep.step(Input::Msg(Envelope {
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
      .any(|act| matches!(act, Action::Persist { .. }))
  );
  let cleared_acts = rep.step_persisted_with(pid_joint, |_| true)?;
  assert!(has_slot_req(&cleared_acts, Slot(0), false));
  assert!(!has_slot_req(&cleared_acts, Slot(0), true));

  // 2. `step_persisted_with` passes exact prior `emitted_persists` to `can_drive_reconfig`.
  for allow_reconfig in [false, true] {
    let mut r2 = Replica::new(cfg_for(a, &[a, b, c]))?;
    step_decided(&mut r2, b, a, Slot(2), 2, b"slot-2")?;
    assert!(!r2.add_learner(d)?.is_empty());
    let hb_acts = r2.step(Input::Msg(Envelope {
      from: d,
      to: a,
      msg: Msg::Heartbeat {
        sender: d,
        committed_slot: Some(Slot(2)),
      },
    }))?;
    let _ = ack_all(&mut r2, hb_acts, &mut Vec::new());
    let snap = Snapshot::new(Slot(1), b"snap-0-1".to_vec());
    let snap_pid = first_pid(&r2.step(Input::InstallSnapshot(snap))?);
    let reconf_acts = r2.begin_reconfig(vec![a, b, d])?;
    let _ = ack_all(&mut r2, reconf_acts, &mut Vec::new());

    let mut snap_emitted = None;
    let snap_out = r2.step_persisted_with(snap_pid, |emitted| {
      snap_emitted = Some(emitted);
      false
    })?;
    assert_eq!(snap_emitted, Some(1));
    let drain_pid = first_pid(&snap_out);
    let mut commit_emitted = None;
    let commit_out = r2.step_persisted_with(drain_pid, |emitted| {
      commit_emitted = Some(emitted);
      allow_reconfig
    })?;
    assert_eq!(commit_emitted, Some(0));
    assert_eq!(has_slot_req(&commit_out, Slot(3), true), allow_reconfig);
  }
  OK
}
