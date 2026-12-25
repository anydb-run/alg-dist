use memento_hash::NodeId;
use quepaxa_io::{
  Action, ConfigCmd, ConsensusErr, DropReason, Envelope, FIRST_STEP, Input, LEADER_PRIORITY, Msg,
  PersistRecord, Proposal, Replica, Slot, Summary, ValueKey,
};

use super::{ack_all, all_envelopes, cfg_for};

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

  let _ = rep.add_learner(d).unwrap();
  let _ = rep.begin_reconfig(vec![a, b, d]).unwrap();
  let (k1, p1) = rep.propose(b"live-slot1".to_vec()).unwrap();
  let _ = ack_all(&mut rep, p1, &mut disk);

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

#[test]
fn r4l4_01_path_a_gap_proposer_blocks_repeated_config_replies_and_recovers() {
  let (a, b, c, d, e, f, g, h) = (
    NodeId(1),
    NodeId(2),
    NodeId(3),
    NodeId(4),
    NodeId(5),
    NodeId(6),
    NodeId(7),
    NodeId(8),
  );
  let mut rep_c = Replica::new(cfg_for(c, &[a, b, c, d, e])).unwrap();
  let mut disk = Vec::new();
  for l in [f, g, h] {
    let _ = rep_c.add_learner(l).unwrap();
  }
  let s0 = rep_c
    .step(Input::Msg(Envelope {
      from: d,
      to: c,
      msg: Msg::Decided {
        slot: Slot(0),
        proposal: Proposal {
          priority: LEADER_PRIORITY,
          key: ValueKey { origin: d, seq: 1 },
          payload: b"s0".to_vec(),
        },
      },
    }))
    .unwrap();
  let _ = ack_all(&mut rep_c, s0, &mut disk);
  let s3 = rep_c
    .step(Input::Msg(Envelope {
      from: d,
      to: c,
      msg: Msg::Decided {
        slot: Slot(3),
        proposal: Proposal {
          priority: LEADER_PRIORITY,
          key: ValueKey { origin: d, seq: 2 },
          payload: b"v3-decided".to_vec(),
        },
      },
    }))
    .unwrap();
  let _ = ack_all(&mut rep_c, s3, &mut disk);

  let joint_h = Proposal {
    priority: LEADER_PRIORITY,
    key: ValueKey { origin: a, seq: 10 },
    payload: ConfigCmd::Joint {
      cfg_epoch: 1,
      old_li: vec![a, b, c, d, e],
      new_li: vec![a, b, f, g, h],
    }
    .encode(),
  };
  // A's RecordReq(1, Joint(H)) starts NOOP gap proposer on C while Slot(3) is decided.
  let req1 = rep_c
    .step(Input::Msg(Envelope {
      from: a,
      to: c,
      msg: Msg::RecordReq {
        slot: Slot(1),
        step: FIRST_STEP,
        cfg_epoch: 0,
        proposal: joint_h.clone(),
      },
    }))
    .unwrap();
  let req1_follow = ack_all(&mut rep_c, req1, &mut disk);
  let noop_prop = all_envelopes(&req1_follow)
    .into_iter()
    .find_map(|env| match env.msg {
      Msg::RecordReq {
        slot: Slot(1),
        step: FIRST_STEP,
        proposal,
        ..
      } if ConfigCmd::is_noop_payload(&proposal.payload) => Some(proposal),
      _ => None,
    })
    .expect("C must start NOOP gap proposer at Slot(1)");

  // Deliver repeated first = Joint(H) replies twice from A and B; C must NEVER adopt Joint(H)
  // even across retries after higher_hint_mask removal, and must emit CatchUpReply each time.
  for _attempt in 0..3 {
    for from in [a, b] {
      let acts = rep_c
        .step(Input::Msg(Envelope {
          from,
          to: c,
          msg: Msg::RecordReply {
            slot: Slot(1),
            req_step: FIRST_STEP,
            cfg_epoch: 0,
            summary: Summary {
              step: FIRST_STEP,
              first: Some(joint_h.clone()),
              prev_agg: None,
            },
          },
        }))
        .unwrap();
      let envs = all_envelopes(&acts);
      assert!(envs.iter().any(|env| matches!(
        &env.msg,
        Msg::CatchUpReply { entry_li, .. } if entry_li.iter().any(|(s, _)| *s == Slot(3))
      )));
      assert!(!envs.iter().any(|env| matches!(
        &env.msg,
        Msg::RecordReq { slot: Slot(1), step: 5, proposal, .. }
          if ConfigCmd::is_config_payload(&proposal.payload)
      )));
      let follow = ack_all(&mut rep_c, acts, &mut disk);
      assert!(
        !follow
          .iter()
          .any(|act| matches!(act, Action::ConfigChanged(_)))
      );
    }
  }

  // Once quorum NOOP replies arrive (d, e), C advances NOOP and commits Skip at Slot(1) without split-brain.
  for req_step in [4_u32, 5_u32, 6_u32] {
    for from in [d, e] {
      let acts = rep_c
        .step(Input::Msg(Envelope {
          from,
          to: c,
          msg: Msg::RecordReply {
            slot: Slot(1),
            req_step,
            cfg_epoch: 0,
            summary: Summary {
              step: req_step,
              first: Some(noop_prop.clone()),
              prev_agg: (req_step >= 5).then(|| noop_prop.clone()),
            },
          },
        }))
        .unwrap();
      let follow = ack_all(&mut rep_c, acts, &mut disk);
      assert!(
        !follow
          .iter()
          .any(|act| matches!(act, Action::ConfigChanged(_)))
      );
    }
  }
  assert!(!rep_c.committed_cfg().is_joint());
}

#[test]
fn r4l4_01_path_b_normal_proposer_blocks_high_slot_config_reply_without_gap() {
  let (a, b, c, d, e, f, g, h) = (
    NodeId(1),
    NodeId(2),
    NodeId(3),
    NodeId(4),
    NodeId(5),
    NodeId(6),
    NodeId(7),
    NodeId(8),
  );
  let mut rep_c = Replica::new(cfg_for(c, &[a, b, c, d, e])).unwrap();
  let mut disk = Vec::new();
  let s0 = rep_c
    .step(Input::Msg(Envelope {
      from: d,
      to: c,
      msg: Msg::Decided {
        slot: Slot(0),
        proposal: Proposal {
          priority: LEADER_PRIORITY,
          key: ValueKey { origin: d, seq: 1 },
          payload: b"s0".to_vec(),
        },
      },
    }))
    .unwrap();
  let _ = ack_all(&mut rep_c, s0, &mut disk);

  // C holds a normal user proposal (is_gap == false) at Slot(1) while Slot(3) is uncommitted in register[3].
  let (user_key, p1) = rep_c.propose(b"c-user-v1".to_vec()).unwrap();
  let _ = ack_all(&mut rep_c, p1, &mut disk);
  let r3 = rep_c
    .step(Input::Msg(Envelope {
      from: d,
      to: c,
      msg: Msg::RecordReq {
        slot: Slot(3),
        step: FIRST_STEP,
        cfg_epoch: 0,
        proposal: Proposal {
          priority: 50,
          key: ValueKey { origin: d, seq: 2 },
          payload: b"v3-uncommitted".to_vec(),
        },
      },
    }))
    .unwrap();
  let _ = ack_all(&mut rep_c, r3, &mut disk);

  let joint_h = Proposal {
    priority: LEADER_PRIORITY,
    key: ValueKey { origin: a, seq: 10 },
    payload: ConfigCmd::Joint {
      cfg_epoch: 1,
      old_li: vec![a, b, c, d, e],
      new_li: vec![a, b, f, g, h],
    }
    .encode(),
  };

  // Even on the very first reply from A and B, normal proposer on C must intercept Joint(H)
  // and emit HigherSlotReject(1, 3) instead of advancing Joint(H) to step 5.
  for _retry in 0..2 {
    for from in [a, b] {
      let acts = rep_c
        .step(Input::Msg(Envelope {
          from,
          to: c,
          msg: Msg::RecordReply {
            slot: Slot(1),
            req_step: FIRST_STEP,
            cfg_epoch: 0,
            summary: Summary {
              step: FIRST_STEP,
              first: Some(joint_h.clone()),
              prev_agg: None,
            },
          },
        }))
        .unwrap();
      let envs = all_envelopes(&acts);
      assert!(envs.iter().any(|env| matches!(
        env.msg,
        Msg::HigherSlotReject {
          rejected_slot: Slot(1),
          higher_slot: Slot(3),
          cfg_epoch: 0,
        }
      )));
      assert!(!envs.iter().any(|env| matches!(
        &env.msg,
        Msg::RecordReq { slot: Slot(1), step: 5, proposal, .. }
          if ConfigCmd::is_config_payload(&proposal.payload)
      )));
      let _ = ack_all(&mut rep_c, acts, &mut disk);
    }
  }

  let user_prop = Proposal {
    priority: 0,
    key: user_key,
    payload: b"c-user-v1".to_vec(),
  };
  for from in [d, e] {
    let acts = rep_c
      .step(Input::Msg(Envelope {
        from,
        to: c,
        msg: Msg::RecordReply {
          slot: Slot(1),
          req_step: FIRST_STEP,
          cfg_epoch: 0,
          summary: Summary {
            step: FIRST_STEP,
            first: Some(user_prop.clone()),
            prev_agg: None,
          },
        },
      }))
      .unwrap();
    let follow = ack_all(&mut rep_c, acts, &mut disk);
    let _ = follow;
  }
  assert!(!rep_c.committed_cfg().is_joint());
}

#[test]
fn r4l4_02_on_propose_enforces_max_pipeline_gap_window() {
  let (a, b, c) = (NodeId(1), NodeId(2), NodeId(3));
  let mut rep = Replica::new(cfg_for(a, &[a, b, c])).unwrap();
  let mut disk = Vec::new();
  let mut key0 = None;
  for i in 0..64_u64 {
    let (k, acts) = rep.propose(format!("op-{i}").into_bytes()).unwrap();
    if i == 0 {
      key0 = Some(k);
    }
    let _ = ack_all(&mut rep, acts, &mut disk);
  }
  let seq_before = disk
    .iter()
    .filter(|r| matches!(r, PersistRecord::Seq { .. }))
    .count();
  assert_eq!(rep.next_open_slot_hint(), Slot(64));

  let err = rep.propose(b"over-window".to_vec()).unwrap_err();
  assert_eq!(
    err,
    ConsensusErr::PipelineFull {
      slot: Slot(64),
      next_commit: Slot(0),
    }
  );
  assert_eq!(rep.next_open_slot_hint(), Slot(64));
  assert_eq!(
    disk
      .iter()
      .filter(|r| matches!(r, PersistRecord::Seq { .. }))
      .count(),
    seq_before
  );

  // Committing Slot(0) shifts next_commit_slot to 1 and opens exactly 1 pipeline slot.
  let d0 = rep
    .step(Input::Msg(Envelope {
      from: b,
      to: a,
      msg: Msg::Decided {
        slot: Slot(0),
        proposal: Proposal {
          priority: LEADER_PRIORITY,
          key: key0.unwrap(),
          payload: b"op-0".to_vec(),
        },
      },
    }))
    .unwrap();
  let _ = ack_all(&mut rep, d0, &mut disk);
  assert_eq!(rep.committed_slot(), Some(Slot(0)));
  let (_k64, acts64) = rep.propose(b"slot-64-ok".to_vec()).unwrap();
  let _ = ack_all(&mut rep, acts64, &mut disk);
  assert_eq!(
    rep.propose(b"slot-65-full".to_vec()).unwrap_err(),
    ConsensusErr::PipelineFull {
      slot: Slot(65),
      next_commit: Slot(1),
    }
  );
}

#[test]
fn r4l4_03_higher_step_config_req_rejected_when_higher_slot_exists() {
  let (a, b, c, d) = (NodeId(1), NodeId(2), NodeId(3), NodeId(4));
  let mut rep = Replica::new(cfg_for(b, &[a, b, c])).unwrap();
  let mut disk = Vec::new();
  let dec1 = rep
    .step(Input::Msg(Envelope {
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
    }))
    .unwrap();
  let _ = ack_all(&mut rep, dec1, &mut disk);

  let joint_s5 = Proposal {
    priority: LEADER_PRIORITY,
    key: ValueKey { origin: a, seq: 2 },
    payload: ConfigCmd::Joint {
      cfg_epoch: 1,
      old_li: vec![a, b, c],
      new_li: vec![a, b, d],
    }
    .encode(),
  };
  let req_acts = rep
    .step(Input::Msg(Envelope {
      from: a,
      to: b,
      msg: Msg::RecordReq {
        slot: Slot(0),
        step: 5,
        cfg_epoch: 0,
        proposal: joint_s5,
      },
    }))
    .unwrap();
  let direct_envs = all_envelopes(&req_acts);
  assert!(direct_envs.iter().any(|env| matches!(
    &env.msg,
    Msg::CatchUpReply { entry_li, .. } if entry_li.iter().any(|(s, _)| *s == Slot(1))
  )));
  let follow = ack_all(&mut rep, req_acts, &mut disk);
  let follow_envs = all_envelopes(&follow);
  assert!(follow_envs.iter().any(|env| matches!(
    &env.msg,
    Msg::RecordReq {
      slot: Slot(0),
      step: FIRST_STEP,
      proposal,
      ..
    } if ConfigCmd::is_noop_payload(&proposal.payload)
  )));
  assert!(
    !direct_envs
      .iter()
      .chain(follow_envs.iter())
      .any(|env| matches!(
        &env.msg,
        Msg::RecordReply {
          slot: Slot(0),
          req_step: 5,
          ..
        }
      ))
  );
}
