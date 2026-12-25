//! Regression tests for AR31_01 (higher-slot reject / snapshot lower bound)
//! and AR31_02 (step >= 8 reply handling, standard max(first), and gap candidate retention).

#[path = "ar31_regress/ar31_02.rs"]
mod ar31_02;

use memento_hash::NodeId;
use quepaxa_io::{
  Action, ConfigCmd, ConsensusCfg, ConsensusErr, DropReason, Envelope, FIRST_STEP, Input,
  LEADER_PRIORITY, Msg, PersistMode, PersistRecord, Proposal, Replica, Slot, Summary, ValueKey,
  VoterPhase,
};

fn cfg_for(id: NodeId, member_li: &[NodeId]) -> ConsensusCfg {
  ConsensusCfg {
    self_id: id,
    member_li: member_li.to_vec(),
    retransmit_tick: 2,
    heartbeat_tick: 4,
    max_payload_byte: 4096,
  }
}

#[ctor::ctor(unsafe)]
fn _log_init() {
  log_init::init();
}

fn ack_all(rep: &mut Replica, acts: Vec<Action>, disk: &mut Vec<PersistRecord>) -> Vec<Action> {
  let mut follow = Vec::new();
  let mut pids = Vec::new();
  for act in acts {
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
        for env in then {
          follow.push(Action::Send(env));
        }
        pids.push(id);
      }
      other => follow.push(other),
    }
  }
  for pid in pids {
    let more = rep.step(Input::Persisted(pid)).unwrap();
    if !more.is_empty() {
      follow.extend(ack_all(rep, more, disk));
    }
  }
  follow
}

fn all_envelopes(acts: &[Action]) -> Vec<Envelope> {
  let mut out = Vec::new();
  for act in acts {
    match act {
      Action::Send(env) => out.push(env.clone()),
      Action::Persist { then, .. } => out.extend(then.iter().cloned()),
      _ => {}
    }
  }
  out
}

fn all_records(acts: &[Action]) -> Vec<PersistRecord> {
  let mut out = Vec::new();
  for act in acts {
    if let Action::Persist { records, .. } = act {
      out.extend(records.iter().cloned());
    }
  }
  out
}

#[test]
fn ar31_01_repeated_higher_slot_reject_preserves_noop_proposer_and_seq() {
  let (a, b, c, d) = (NodeId(1), NodeId(2), NodeId(3), NodeId(4));
  let mut rep = Replica::new(cfg_for(a, &[a, b, c])).unwrap();
  let mut disk = Vec::new();

  // Commit slots 0..5 so next_commit_slot == 5.
  for s in 0..5_u64 {
    let (_, acts) = rep.propose(format!("seed-{s}").into_bytes()).unwrap();
    let _ = ack_all(&mut rep, acts, &mut disk);
    let reply_step = FIRST_STEP;
    let r_acts = rep
      .step(Input::Msg(Envelope {
        from: b,
        to: a,
        msg: Msg::RecordReply {
          slot: Slot(s),
          req_step: reply_step,
          cfg_epoch: 0,
          summary: Summary {
            step: reply_step,
            first: Some(Proposal {
              priority: LEADER_PRIORITY,
              key: ValueKey {
                origin: a,
                seq: s + 1,
              },
              payload: format!("seed-{s}").into_bytes(),
            }),
            prev_agg: None,
          },
        },
      }))
      .unwrap();
    let _ = ack_all(&mut rep, r_acts, &mut disk);
  }
  assert_eq!(rep.next_commit_slot(), Slot(5));

  // Register learner D and catch it up to Slot(5) so begin_reconfig submits Joint at Slot(5).
  let _ = rep.add_learner(d).unwrap();
  let catchup_d = rep
    .step(Input::Msg(Envelope {
      from: d,
      to: a,
      msg: Msg::CatchUpReq { from_slot: Slot(5) },
    }))
    .unwrap();
  let _ = ack_all(&mut rep, catchup_d, &mut disk);

  // Initiate reconfiguration at Slot(5): register[5] persists Joint at FIRST_STEP.
  let reconf_acts = rep.begin_reconfig(vec![a, b, d]).unwrap();
  let _ = ack_all(&mut rep, reconf_acts, &mut disk);

  // First HigherSlotReject(5, 6, 0) from B aborts Joint and starts NOOP proposer at Slot(5).
  let rej1 = rep
    .step(Input::Msg(Envelope {
      from: b,
      to: a,
      msg: Msg::HigherSlotReject {
        rejected_slot: Slot(5),
        higher_slot: Slot(6),
        cfg_epoch: 0,
      },
    }))
    .unwrap();
  let first_envs = all_envelopes(&rej1);
  assert!(
    first_envs
      .iter()
      .any(|e| matches!(&e.msg, Msg::CatchUpReq { from_slot: Slot(5) })),
    "first reject should emit CatchUpReq, got {first_envs:?}"
  );
  let initial_noop_key = first_envs
    .iter()
    .find_map(|e| match &e.msg {
      Msg::RecordReq {
        slot: Slot(5),
        step: FIRST_STEP,
        proposal,
        ..
      } if ConfigCmd::is_noop_payload(&proposal.payload) => Some(proposal.key),
      _ => None,
    })
    .expect("first reject must start NOOP proposer at Slot(5)");
  let _ = ack_all(&mut rep, rej1, &mut disk);
  let seq_records_before = disk
    .iter()
    .filter(|r| matches!(r, PersistRecord::Seq { .. }))
    .count();

  // Repeated HigherSlotRejects from B and C must not remove the active NOOP proposer,
  // must not persist new Seq records, and must not re-send CatchUpReq.
  for from in [b, c, b, c] {
    let dup_rej = rep
      .step(Input::Msg(Envelope {
        from,
        to: a,
        msg: Msg::HigherSlotReject {
          rejected_slot: Slot(5),
          higher_slot: Slot(6),
          cfg_epoch: 0,
        },
      }))
      .unwrap();
    let recs = all_records(&dup_rej);
    assert!(
      !recs.iter().any(|r| matches!(r, PersistRecord::Seq { .. })),
      "repeated HigherSlotReject must not allocate new seq: {recs:?}"
    );
    let envs = all_envelopes(&dup_rej);
    assert!(
      !envs
        .iter()
        .any(|e| matches!(&e.msg, Msg::CatchUpReq { .. })),
      "repeated HigherSlotReject must not re-emit CatchUpReq: {envs:?}"
    );
    let _ = ack_all(&mut rep, dup_rej, &mut disk);
  }
  let seq_records_after = disk
    .iter()
    .filter(|r| matches!(r, PersistRecord::Seq { .. }))
    .count();
  assert_eq!(seq_records_after, seq_records_before);

  // Advance ticks past retransmit_tick and confirm the same own_key is retained on retransmit.
  for _ in 0..2 {
    let tick_acts = rep.step(Input::Tick).unwrap();
    for env in all_envelopes(&tick_acts) {
      if let Msg::RecordReq {
        slot: Slot(5),
        step: FIRST_STEP,
        proposal,
        ..
      } = env.msg
      {
        assert!(ConfigCmd::is_noop_payload(&proposal.payload));
        assert_eq!(proposal.key, initial_noop_key);
      }
    }
  }
}

#[test]
fn ar31_01_higher_slot_reject_preserves_active_user_proposal_and_fast_path() {
  let (a, b, c, d, e) = (NodeId(1), NodeId(2), NodeId(3), NodeId(4), NodeId(5));
  let mut rep = Replica::new(cfg_for(a, &[a, b, c, d, e])).unwrap();
  let mut disk = Vec::new();

  // Node A (preferred Leader) starts normal user proposal v1 at Slot(0).
  let (v1_key, p_acts) = rep.propose(b"user-v1".to_vec()).unwrap();
  let _ = ack_all(&mut rep, p_acts, &mut disk);

  // Collect one fast-path reply from B (now 2/3 votes: A + B, still waiting for 3rd vote).
  let r_b = rep
    .step(Input::Msg(Envelope {
      from: b,
      to: a,
      msg: Msg::RecordReply {
        slot: Slot(0),
        req_step: FIRST_STEP,
        cfg_epoch: 0,
        summary: Summary {
          step: FIRST_STEP,
          first: Some(Proposal {
            priority: LEADER_PRIORITY,
            key: v1_key,
            payload: b"user-v1".to_vec(),
          }),
          prev_agg: None,
        },
      },
    }))
    .unwrap();
  let _ = ack_all(&mut rep, r_b, &mut disk);
  assert_eq!(rep.fast_path_count(), 0);

  // Concurrent Joint RecordReq from C overwrites A's register_map[0].agg with Joint.
  let joint_req = rep
    .step(Input::Msg(Envelope {
      from: c,
      to: a,
      msg: Msg::RecordReq {
        slot: Slot(0),
        step: FIRST_STEP,
        cfg_epoch: 0,
        proposal: Proposal {
          priority: 100,
          key: ValueKey { origin: c, seq: 99 },
          payload: ConfigCmd::Joint {
            cfg_epoch: 1,
            old_li: vec![a, b, c, d, e],
            new_li: vec![a, b, c, d],
          }
          .encode(),
        },
      },
    }))
    .unwrap();
  let _ = ack_all(&mut rep, joint_req, &mut disk);

  // Deliver HigherSlotReject(0, 1, 0) from B while v1 is active on proposer_map[0].
  let rej = rep
    .step(Input::Msg(Envelope {
      from: b,
      to: a,
      msg: Msg::HigherSlotReject {
        rejected_slot: Slot(0),
        higher_slot: Slot(1),
        cfg_epoch: 0,
      },
    }))
    .unwrap();
  assert!(
    rej.is_empty(),
    "active user proposal must ignore HigherSlotReject without dropping proposer: {rej:?}"
  );

  // 3rd matching reply from D must still complete Leader fast path using prior B + A + D votes.
  let r_d = rep
    .step(Input::Msg(Envelope {
      from: d,
      to: a,
      msg: Msg::RecordReply {
        slot: Slot(0),
        req_step: FIRST_STEP,
        cfg_epoch: 0,
        summary: Summary {
          step: FIRST_STEP,
          first: Some(Proposal {
            priority: LEADER_PRIORITY,
            key: v1_key,
            payload: b"user-v1".to_vec(),
          }),
          prev_agg: None,
        },
      },
    }))
    .unwrap();
  let follow = ack_all(&mut rep, r_d, &mut disk);
  assert!(follow.iter().any(|act| matches!(
    act,
    Action::Commit {
      slot: Slot(0),
      key,
      payload,
    } if *key == v1_key && payload == b"user-v1"
  )));
  assert_eq!(rep.fast_path_count(), 1);
}

#[test]
fn ar31_01_compacted_effective_slot_not_aborted_and_auto_finalize_completes() {
  let (a, b, c, d) = (NodeId(1), NodeId(2), NodeId(3), NodeId(4));
  let mut rep = Replica::new(cfg_for(a, &[a, b, c])).unwrap();
  let mut disk = Vec::new();
  let _ = rep.add_learner(d).unwrap();

  // Catch up D to empty frontier via Heartbeat exchange so begin_reconfig launches Joint at Slot(0).
  let hb_d = rep
    .step(Input::Msg(Envelope {
      from: d,
      to: a,
      msg: Msg::CatchUpReq { from_slot: Slot(0) },
    }))
    .unwrap();
  let _ = ack_all(&mut rep, hb_d, &mut disk);
  let begin_acts = rep.begin_reconfig(vec![a, b, d]).unwrap();
  let joint_payload = ConfigCmd::Joint {
    cfg_epoch: 1,
    old_li: vec![a, b, c],
    new_li: vec![a, b, d],
  }
  .encode();
  let joint_key = all_envelopes(&begin_acts)
    .iter()
    .find_map(|e| match &e.msg {
      Msg::RecordReq {
        slot: Slot(0),
        proposal,
        ..
      } if proposal.payload == joint_payload => Some(proposal.key),
      _ => None,
    })
    .expect("begin_reconfig must emit Joint RecordReq at Slot(0)");
  let _ = ack_all(&mut rep, begin_acts, &mut disk);

  // Commit Joint at Slot(0) -> effective_slot = Slot(1) and auto_finalize starts Finalize at Slot(1).
  let j_dec = rep
    .step(Input::Msg(Envelope {
      from: b,
      to: a,
      msg: Msg::Decided {
        slot: Slot(0),
        proposal: Proposal {
          priority: LEADER_PRIORITY,
          key: joint_key,
          payload: joint_payload,
        },
      },
    }))
    .unwrap();
  let _ = ack_all(&mut rep, j_dec, &mut disk);
  assert!(matches!(
    rep.committed_cfg().phase,
    VoterPhase::Joint { .. }
  ));
  assert_eq!(rep.committed_cfg().effective_slot, Slot(1));

  // Block Finalize at Slot(1) with Msg::Decided(Slot(2)) so Finalize aborts into JointCommitted
  // and starts NOOP at Slot(1); re-delivering Slot(2) must not reset active NOOP(1).
  let s2_prop = Proposal {
    priority: 50,
    key: ValueKey { origin: b, seq: 88 },
    payload: b"block-s2".to_vec(),
  };
  let s2_dec = rep
    .step(Input::Msg(Envelope {
      from: b,
      to: a,
      msg: Msg::Decided {
        slot: Slot(2),
        proposal: s2_prop.clone(),
      },
    }))
    .unwrap();
  let _ = ack_all(&mut rep, s2_dec, &mut disk);

  let seq_before_redeliver = disk
    .iter()
    .filter(|r| matches!(r, PersistRecord::Seq { .. }))
    .count();
  let s2_dup = rep
    .step(Input::Msg(Envelope {
      from: b,
      to: a,
      msg: Msg::Decided {
        slot: Slot(2),
        proposal: s2_prop,
      },
    }))
    .unwrap();
  let dup_after = ack_all(&mut rep, s2_dup, &mut disk);
  assert_eq!(
    disk
      .iter()
      .filter(|r| matches!(r, PersistRecord::Seq { .. }))
      .count(),
    seq_before_redeliver
  );
  assert!(
    !all_envelopes(&dup_after)
      .into_iter()
      .any(|e| matches!(e.msg, Msg::RecordReq { slot: Slot(1), .. }))
  );

  let s1_skip = rep
    .step(Input::Msg(Envelope {
      from: b,
      to: a,
      msg: Msg::Decided {
        slot: Slot(1),
        proposal: Proposal {
          priority: 0,
          key: ValueKey { origin: a, seq: 90 },
          payload: ConfigCmd::encode_noop(),
        },
      },
    }))
    .unwrap();
  let after_s1 = ack_all(&mut rep, s1_skip, &mut disk);
  assert_eq!(rep.committed_slot(), Some(Slot(2)));
  assert!(all_envelopes(&after_s1).into_iter().any(|env| {
    matches!(
      env.msg,
      Msg::RecordReq {
        slot: Slot(3),
        proposal,
        ..
      } if ConfigCmd::is_config_payload(&proposal.payload)
    )
  }));

  // Block Finalize at Slot(3) with Decided(Slot(4)), compact through Slot(1),
  // and verify Slot(1) stays compacted without stalling auto_finalize at Slot(5).
  let s4_prop = Proposal {
    priority: 50,
    key: ValueKey { origin: b, seq: 89 },
    payload: b"block-s4".to_vec(),
  };
  let s4_dec = rep
    .step(Input::Msg(Envelope {
      from: b,
      to: a,
      msg: Msg::Decided {
        slot: Slot(4),
        proposal: s4_prop.clone(),
      },
    }))
    .unwrap();
  let _ = ack_all(&mut rep, s4_dec, &mut disk);

  let (_snap, compact_act) = rep.compact_through(Slot(1), vec![1, 2, 3]).unwrap();
  let _ = ack_all(&mut rep, vec![compact_act], &mut disk);
  assert_eq!(rep.snap_through(), Some(Slot(1)));

  let s4_dup = rep
    .step(Input::Msg(Envelope {
      from: b,
      to: a,
      msg: Msg::Decided {
        slot: Slot(4),
        proposal: s4_prop,
      },
    }))
    .unwrap();
  let _ = ack_all(&mut rep, s4_dup, &mut disk);
  assert_eq!(rep.snap_through(), Some(Slot(1)));

  let s3_skip = rep
    .step(Input::Msg(Envelope {
      from: b,
      to: a,
      msg: Msg::Decided {
        slot: Slot(3),
        proposal: Proposal {
          priority: 0,
          key: ValueKey { origin: a, seq: 91 },
          payload: ConfigCmd::encode_noop(),
        },
      },
    }))
    .unwrap();
  let after_s3 = ack_all(&mut rep, s3_skip, &mut disk);
  let finalize_sent = all_envelopes(&after_s3).into_iter().any(|env| {
    matches!(
      env.msg,
      Msg::RecordReq {
        slot: Slot(5),
        proposal,
        ..
      } if ConfigCmd::is_config_payload(&proposal.payload)
    )
  });
  assert!(
    finalize_sent,
    "auto_finalize must submit Finalize at Slot(5) after compacted effective_slot"
  );
}

#[test]
fn ar41_01_active_noop_at_effective_slot_survives_repeated_high_slot_msgs() {
  let (a, b, c, d) = (NodeId(1), NodeId(2), NodeId(3), NodeId(4));
  let mut rep = Replica::new(cfg_for(a, &[a, b, c])).unwrap();
  let mut disk = Vec::new();
  let _ = rep.add_learner(d).unwrap();
  let hb_d = rep
    .step(Input::Msg(Envelope {
      from: d,
      to: a,
      msg: Msg::CatchUpReq { from_slot: Slot(0) },
    }))
    .unwrap();
  let _ = ack_all(&mut rep, hb_d, &mut disk);

  let joint_payload = ConfigCmd::Joint {
    cfg_epoch: 1,
    old_li: vec![a, b, c],
    new_li: vec![a, b, d],
  }
  .encode();
  let begin_acts = rep.begin_reconfig(vec![a, b, d]).unwrap();
  let joint_key = all_envelopes(&begin_acts)
    .iter()
    .find_map(|e| match &e.msg {
      Msg::RecordReq {
        slot: Slot(0),
        proposal,
        ..
      } if proposal.payload == joint_payload => Some(proposal.key),
      _ => None,
    })
    .unwrap();
  let _ = ack_all(&mut rep, begin_acts, &mut disk);

  let j_dec = rep
    .step(Input::Msg(Envelope {
      from: b,
      to: a,
      msg: Msg::Decided {
        slot: Slot(0),
        proposal: Proposal {
          priority: LEADER_PRIORITY,
          key: joint_key,
          payload: joint_payload,
        },
      },
    }))
    .unwrap();
  let _ = ack_all(&mut rep, j_dec, &mut disk);

  // Trigger Finalize(1) backoff via Decided(Slot(2)): creates NOOP proposer at Slot(1).
  let v2 = Proposal {
    priority: 50,
    key: ValueKey { origin: b, seq: 81 },
    payload: b"v2".to_vec(),
  };
  let d2 = rep
    .step(Input::Msg(Envelope {
      from: b,
      to: a,
      msg: Msg::Decided {
        slot: Slot(2),
        proposal: v2.clone(),
      },
    }))
    .unwrap();
  let d2_follow = ack_all(&mut rep, d2, &mut disk);
  let noop_prop = all_envelopes(&d2_follow)
    .into_iter()
    .find_map(|e| match e.msg {
      Msg::RecordReq {
        slot: Slot(1),
        step: FIRST_STEP,
        proposal,
        ..
      } if ConfigCmd::is_noop_payload(&proposal.payload) => Some(proposal),
      _ => None,
    })
    .expect("backoff must launch NOOP at Slot(1)");

  // Advance NOOP(1) to step 5 before injecting repeated higher-slot notifications.
  let r4 = rep
    .step(Input::Msg(Envelope {
      from: b,
      to: a,
      msg: Msg::RecordReply {
        slot: Slot(1),
        req_step: FIRST_STEP,
        cfg_epoch: 1,
        summary: Summary {
          step: FIRST_STEP,
          first: Some(noop_prop.clone()),
          prev_agg: None,
        },
      },
    }))
    .unwrap();
  let r4_follow = ack_all(&mut rep, r4, &mut disk);
  assert!(all_envelopes(&r4_follow).into_iter().any(|e| matches!(
    e.msg,
    Msg::RecordReq { slot: Slot(1), step: 5, proposal, .. } if proposal.key == noop_prop.key
  )));

  let seq_before = disk
    .iter()
    .filter(|r| matches!(r, PersistRecord::Seq { .. }))
    .count();
  let v3 = Proposal {
    priority: 50,
    key: ValueKey { origin: b, seq: 82 },
    payload: b"v3".to_vec(),
  };
  for msg in [
    Msg::Decided {
      slot: Slot(2),
      proposal: v2.clone(),
    },
    Msg::Decided {
      slot: Slot(3),
      proposal: v3.clone(),
    },
    Msg::CatchUpReply {
      entry_li: vec![(Slot(2), v2), (Slot(3), v3)],
      snap_slot: None,
    },
  ] {
    let acts = rep
      .step(Input::Msg(Envelope {
        from: b,
        to: a,
        msg,
      }))
      .unwrap();
    let follow = ack_all(&mut rep, acts, &mut disk);
    assert!(
      !all_envelopes(&follow)
        .into_iter()
        .any(|e| matches!(e.msg, Msg::RecordReq { slot: Slot(1), .. }))
    );
    assert_eq!(
      disk
        .iter()
        .filter(|r| matches!(r, PersistRecord::Seq { .. }))
        .count(),
      seq_before
    );
  }

  // Remaining replies at step 5 -> 6 still match original noop_prop.key, commit Skip(1),
  // and let auto_finalize propose Finalize at Slot(4).
  for req_step in [5_u32, 6_u32] {
    let acts = rep
      .step(Input::Msg(Envelope {
        from: b,
        to: a,
        msg: Msg::RecordReply {
          slot: Slot(1),
          req_step,
          cfg_epoch: 1,
          summary: Summary {
            step: req_step,
            first: Some(noop_prop.clone()),
            prev_agg: Some(noop_prop.clone()),
          },
        },
      }))
      .unwrap();
    let follow = ack_all(&mut rep, acts, &mut disk);
    if req_step == 6 {
      assert!(
        follow
          .iter()
          .any(|act| matches!(act, Action::Skip { slot: Slot(1) }))
      );
      assert!(all_envelopes(&follow).into_iter().any(|e| matches!(
        e.msg,
        Msg::RecordReq { slot: Slot(4), proposal, .. }
          if ConfigCmd::is_config_payload(&proposal.payload)
      )));
    }
  }
}

#[test]
fn ar41_02_fence_clears_reconfig_and_emits_zero_persist_or_send_in_same_step() {
  let (a, b, c, d) = (NodeId(1), NodeId(2), NodeId(3), NodeId(4));
  let mut rep = Replica::new(cfg_for(a, &[a, b, c])).unwrap();
  let mut disk = Vec::new();
  let (k0, p0) = rep.propose(b"slot0-v0".to_vec()).unwrap();
  let _ = ack_all(&mut rep, p0, &mut disk);
  let dec0 = rep
    .step(Input::Msg(Envelope {
      from: b,
      to: a,
      msg: Msg::Decided {
        slot: Slot(0),
        proposal: Proposal {
          priority: LEADER_PRIORITY,
          key: k0,
          payload: b"slot0-v0".to_vec(),
        },
      },
    }))
    .unwrap();
  let _ = ack_all(&mut rep, dec0, &mut disk);

  // Put replica in `WaitingCatchup` and enqueue a live local proposal at Slot(1).
  let _ = rep.add_learner(d).unwrap();
  let _ = rep.begin_reconfig(vec![a, b, d]).unwrap();
  let (k1, p1) = rep.propose(b"live-slot1".to_vec()).unwrap();
  let _ = ack_all(&mut rep, p1, &mut disk);

  // Conflicting Decided(Slot(0)) triggers `fence()` inside `step`: must drop local proposal
  // and emit zero `Persist` or `Send` actions in the same step.
  let fence_out = rep
    .step(Input::Msg(Envelope {
      from: c,
      to: a,
      msg: Msg::Decided {
        slot: Slot(0),
        proposal: Proposal {
          priority: LEADER_PRIORITY,
          key: ValueKey { origin: c, seq: 99 },
          payload: b"conflicting-v0".to_vec(),
        },
      },
    }))
    .unwrap();
  assert!(rep.is_fenced());
  assert!(fence_out.iter().any(|act| matches!(
    act,
    Action::Dropped {
      key,
      reason: DropReason::Fenced,
      ..
    } if *key == k1
  )));
  assert!(
    !fence_out
      .iter()
      .any(|act| { matches!(act, Action::Persist { .. } | Action::Send(_)) })
  );
  assert_eq!(rep.step(Input::Tick).unwrap_err(), ConsensusErr::Fenced);
}
