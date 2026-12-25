use memento_hash::NodeId;
use quepaxa_io::{
  Action, ConfigCmd, Envelope, FIRST_STEP, Input, LEADER_PRIORITY, Msg, Proposal, Replica, Slot,
  Summary, ValueKey,
};

use super::{ack_all, all_envelopes, cfg_for};

#[test]
fn ar51_01_non_leader_gap_and_local_reply_cannot_promote_config_with_noop() {
  let (n1, n2, n3, n4, n5, n6, n7, n8) = (
    NodeId(1),
    NodeId(2),
    NodeId(3),
    NodeId(4),
    NodeId(5),
    NodeId(6),
    NodeId(7),
    NodeId(8),
  );
  let old_li = [n1, n2, n3, n4, n5];
  let new_li = vec![n1, n2, n6, n7, n8];
  let joint = Proposal {
    priority: LEADER_PRIORITY,
    key: ValueKey { origin: n3, seq: 1 },
    payload: ConfigCmd::Joint {
      cfg_epoch: 1,
      old_li: old_li.to_vec(),
      new_li,
    }
    .encode(),
  };
  let dec0_msg = Msg::Decided {
    slot: Slot(0),
    proposal: Proposal {
      priority: LEADER_PRIORITY,
      key: ValueKey { origin: n1, seq: 0 },
      payload: b"v0".to_vec(),
    },
  };

  // Path A: non-leader N2 receives Joint at Slot(1) before seeing Slot(3), then learns uncommitted
  // Slot(3) and starts a stalled gap proposer via drive_stalled_gaps + drive_proposer_local.
  let mut rep2 = Replica::new(cfg_for(n2, &old_li)).unwrap();
  let mut disk2 = Vec::new();
  let d0 = rep2
    .step(Input::Msg(Envelope {
      from: n1,
      to: n2,
      msg: dec0_msg.clone(),
    }))
    .unwrap();
  let _ = ack_all(&mut rep2, d0, &mut disk2);

  let j1 = rep2
    .step(Input::Msg(Envelope {
      from: n1,
      to: n2,
      msg: Msg::RecordReq {
        slot: Slot(1),
        step: FIRST_STEP,
        cfg_epoch: 0,
        proposal: joint.clone(),
      },
    }))
    .unwrap();
  let _ = ack_all(&mut rep2, j1, &mut disk2);

  let r3 = rep2
    .step(Input::Msg(Envelope {
      from: n4,
      to: n2,
      msg: Msg::RecordReq {
        slot: Slot(3),
        step: FIRST_STEP,
        cfg_epoch: 0,
        proposal: Proposal {
          priority: 10,
          key: ValueKey { origin: n4, seq: 1 },
          payload: b"v3".to_vec(),
        },
      },
    }))
    .unwrap();
  let _ = ack_all(&mut rep2, r3, &mut disk2);

  let mut gap_envs = Vec::new();
  for _ in 0..6 {
    let ticks = rep2.step(Input::Tick).unwrap();
    let follow = ack_all(&mut rep2, ticks, &mut disk2);
    gap_envs.extend(all_envelopes(&follow));
  }
  let noop_prop = gap_envs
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
    .expect("N2 must start a NOOP gap proposer at Slot(1)");

  let mut step5_envs = Vec::new();
  for from in [n4, n5] {
    let acts = rep2
      .step(Input::Msg(Envelope {
        from,
        to: n2,
        msg: Msg::RecordReply {
          slot: Slot(1),
          req_step: FIRST_STEP,
          cfg_epoch: 0,
          summary: Summary {
            step: FIRST_STEP,
            first: Some(noop_prop.clone()),
            prev_agg: None,
          },
        },
      }))
      .unwrap();
    let follow = ack_all(&mut rep2, acts, &mut disk2);
    step5_envs.extend(all_envelopes(&follow));
  }
  assert!(step5_envs.iter().any(|env| matches!(
    &env.msg,
    Msg::RecordReq {
      slot: Slot(1),
      step: 5,
      proposal,
      ..
    } if ConfigCmd::is_noop_payload(&proposal.payload)
  )));
  assert!(!step5_envs.iter().any(|env| matches!(
    &env.msg,
    Msg::RecordReq {
      slot: Slot(1),
      step: 5,
      proposal,
      ..
    } if ConfigCmd::is_config_payload(&proposal.payload)
  )));
  assert_eq!(rep2.committed_cfg().cfg_epoch, 0);

  // Path B: even if N2 has not seen Slot(3) yet (cfg_filter == None), mixing 1 Joint reply (n3)
  // with local u1 (n2) and NOOP (n4) at FIRST_STEP must not promote Joint to step = 5.
  let mut rep2_blind = Replica::new(cfg_for(n2, &old_li)).unwrap();
  let mut disk_b = Vec::new();
  let d0_b = rep2_blind
    .step(Input::Msg(Envelope {
      from: n1,
      to: n2,
      msg: dec0_msg,
    }))
    .unwrap();
  let _ = ack_all(&mut rep2_blind, d0_b, &mut disk_b);
  let (user_key, p1_b) = rep2_blind.propose(b"u1".to_vec()).unwrap();
  let _ = ack_all(&mut rep2_blind, p1_b, &mut disk_b);

  let j_reply = rep2_blind
    .step(Input::Msg(Envelope {
      from: n3,
      to: n2,
      msg: Msg::RecordReply {
        slot: Slot(1),
        req_step: FIRST_STEP,
        cfg_epoch: 0,
        summary: Summary {
          step: FIRST_STEP,
          first: Some(joint.clone()),
          prev_agg: None,
        },
      },
    }))
    .unwrap();
  let _ = ack_all(&mut rep2_blind, j_reply, &mut disk_b);

  let n4_reply = rep2_blind
    .step(Input::Msg(Envelope {
      from: n4,
      to: n2,
      msg: Msg::RecordReply {
        slot: Slot(1),
        req_step: FIRST_STEP,
        cfg_epoch: 0,
        summary: Summary {
          step: FIRST_STEP,
          first: Some(noop_prop),
          prev_agg: None,
        },
      },
    }))
    .unwrap();
  let blind_step5 = all_envelopes(&ack_all(&mut rep2_blind, n4_reply, &mut disk_b));
  assert!(blind_step5.iter().any(|env| matches!(
    &env.msg,
    Msg::RecordReq {
      slot: Slot(1),
      step: 5,
      proposal,
      ..
    } if proposal.key == user_key && !ConfigCmd::is_config_payload(&proposal.payload)
  )));
  assert!(!blind_step5.iter().any(|env| matches!(
    &env.msg,
    Msg::RecordReq {
      slot: Slot(1),
      step: 5,
      proposal,
      ..
    } if ConfigCmd::is_config_payload(&proposal.payload)
  )));

  // Path C: N4 holding Decided(Slot(3)) must reject even step = 5 Joint RecordReq at Slot(1).
  let mut rep4 = Replica::new(cfg_for(n4, &old_li)).unwrap();
  let mut disk4 = Vec::new();
  let d3 = rep4
    .step(Input::Msg(Envelope {
      from: n5,
      to: n4,
      msg: Msg::Decided {
        slot: Slot(3),
        proposal: Proposal {
          priority: LEADER_PRIORITY,
          key: ValueKey { origin: n5, seq: 3 },
          payload: b"v3-decided".to_vec(),
        },
      },
    }))
    .unwrap();
  let _ = ack_all(&mut rep4, d3, &mut disk4);
  let rej5 = rep4
    .step(Input::Msg(Envelope {
      from: n2,
      to: n4,
      msg: Msg::RecordReq {
        slot: Slot(1),
        step: 5,
        cfg_epoch: 0,
        proposal: joint,
      },
    }))
    .unwrap();
  let rej5_direct = all_envelopes(&rej5);
  assert!(rej5_direct.iter().any(|env| matches!(
    &env.msg,
    Msg::CatchUpReply { entry_li, .. } if entry_li.iter().any(|(s, _)| *s == Slot(3))
  )));
  let rej5_follow = all_envelopes(&ack_all(&mut rep4, rej5, &mut disk4));
  assert!(
    !rej5_direct
      .iter()
      .chain(rej5_follow.iter())
      .any(|env| matches!(
        &env.msg,
        Msg::RecordReply {
          slot: Slot(1),
          req_step: 5,
          ..
        }
      ))
  );
}

#[test]
fn ar51_02_on_catch_up_req_never_sends_unpersisted_decided_entries() {
  let (a, b, c) = (NodeId(1), NodeId(2), NodeId(3));
  let mut rep = Replica::new(cfg_for(a, &[a, b, c])).unwrap();
  let mut disk = Vec::new();

  let dec_acts = rep
    .step(Input::Msg(Envelope {
      from: b,
      to: a,
      msg: Msg::Decided {
        slot: Slot(0),
        proposal: Proposal {
          priority: LEADER_PRIORITY,
          key: ValueKey { origin: b, seq: 1 },
          payload: b"decided-0".to_vec(),
        },
      },
    }))
    .unwrap();
  let persist_count = dec_acts
    .iter()
    .filter(|act| matches!(act, Action::Persist { .. }))
    .count();
  assert_eq!(persist_count, 1);

  // While Slot(0) is in unpersisted_slots, CatchUpReq must emit zero CatchUpReply entries.
  let before_acts = rep
    .step(Input::Msg(Envelope {
      from: c,
      to: a,
      msg: Msg::CatchUpReq { from_slot: Slot(0) },
    }))
    .unwrap();
  let before_envs = all_envelopes(&before_acts);
  assert!(
    !before_envs
      .iter()
      .any(|env| matches!(env.msg, Msg::CatchUpReply { .. }))
  );

  let _ = ack_all(&mut rep, dec_acts, &mut disk);
  let after_acts = rep
    .step(Input::Msg(Envelope {
      from: c,
      to: a,
      msg: Msg::CatchUpReq { from_slot: Slot(0) },
    }))
    .unwrap();
  let after_envs = all_envelopes(&after_acts);
  assert!(after_envs.iter().any(|env| matches!(
    &env.msg,
    Msg::CatchUpReply {
      entry_li,
      snap_slot: None,
    } if entry_li.len() == 1
      && entry_li[0].0 == Slot(0)
      && entry_li[0].1.payload == b"decided-0"
  )));
}

#[test]
fn ar51_03_drive_stalled_gaps_respects_exclusive_max_pipeline_gap() {
  let (a, b, c) = (NodeId(1), NodeId(2), NodeId(3));
  let mut rep = Replica::new(cfg_for(b, &[a, b, c])).unwrap();
  let mut disk = Vec::new();

  let dec65 = rep
    .step(Input::Msg(Envelope {
      from: a,
      to: b,
      msg: Msg::Decided {
        slot: Slot(65),
        proposal: Proposal {
          priority: LEADER_PRIORITY,
          key: ValueKey { origin: a, seq: 65 },
          payload: b"op-65".to_vec(),
        },
      },
    }))
    .unwrap();
  let _ = ack_all(&mut rep, dec65, &mut disk);

  let mut gap_envs = Vec::new();
  for _ in 0..6 {
    let ticks = rep.step(Input::Tick).unwrap();
    let follow = ack_all(&mut rep, ticks, &mut disk);
    gap_envs.extend(all_envelopes(&follow));
  }
  assert!(gap_envs.iter().any(|env| matches!(
    &env.msg,
    Msg::RecordReq {
      slot: Slot(63),
      step: FIRST_STEP,
      proposal,
      ..
    } if ConfigCmd::is_noop_payload(&proposal.payload)
  )));
  assert!(
    !gap_envs
      .iter()
      .any(|env| matches!(env.msg, Msg::RecordReq { slot: Slot(64), .. }))
  );
}
