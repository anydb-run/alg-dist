//! Protocol step handlers for proposals, consensus messages, ticks, snapshots, and commits.

use std::collections::btree_map::Entry as BTreeEntry;

use memento_hash::NodeId;

use super::{
  Replica,
  reconfig::quorum_spec_for,
  types::{Action, MAX_PIPELINE_GAP, PersistEffect, ReconfigStage, StepBuf},
};
use crate::{
  config::ConfigCmd,
  durable::{PersistId, PersistMode, PersistRecord, Snapshot},
  error::{ConsensusErr, ConsensusResult},
  msg::{Envelope, Msg},
  proposal::{FIRST_STEP, MAX_STEP, Proposal, Slot, Step, ValueKey},
  proposer::{Progress, ProposerRole, Reply, SlotProposer},
};

impl Replica {
  pub(super) fn on_persisted_inner(
    &mut self,
    id: PersistId,
    can_drive_reconfig: impl FnOnce(usize) -> bool,
    out: &mut Vec<Action>,
  ) {
    let Some(pending) = self.pending_persist.remove(&id) else {
      return;
    };
    for slot in pending.slots {
      if let Some(count) = self.unpersisted_slots.get_mut(&slot) {
        if *count <= 1 {
          self.unpersisted_slots.remove(&slot);
        } else {
          *count -= 1;
        }
      }
    }
    let mut check_drain = false;
    let mut check_reconfig = false;
    for effect in pending.effects {
      match effect {
        PersistEffect::Commits {
          entries,
          new_next_commit,
        } => {
          self.durable_next_commit_slot = self.durable_next_commit_slot.max(new_next_commit);
          for (slot, key, payload) in entries {
            self.live_proposals.remove(&key);
            if let Some(cmd) = ConfigCmd::decode(&payload) {
              if let Ok(Some(next_cfg)) = self.apply_committed_config_cmd(slot, cmd) {
                self.on_committed_config_applied(next_cfg.effective_slot, out);
                if self.snap_through.is_none_or(|s| slot > s) {
                  out.push(Action::ConfigChanged(next_cfg));
                }
                check_reconfig = true;
              }
            } else if self.snap_through.is_none_or(|s| slot > s) {
              out.push(Action::Commit { slot, key, payload });
            }
          }
          if self.reconfig_state.is_some() {
            check_reconfig = true;
          }
        }
        PersistEffect::Compact { through } => {
          if self.snap_through.is_none_or(|prev| through > prev) {
            self.snap_through = Some(through);
            self.prune_through(through, false, out);
          }
          if self.pending_snap_through == Some(through) {
            self.pending_snap_through = None;
          }
        }
        PersistEffect::InstallSnapshot(snap) => {
          let through = snap.through_slot;
          if self.snap_through.is_none_or(|prev| through > prev) {
            self.snap_through = Some(through);
          }
          if self.pending_snap_through == Some(through) {
            self.pending_snap_through = None;
          }
          let snap_next = through.0.saturating_add(1);
          self.next_commit_slot = self.next_commit_slot.max(snap_next);
          self.durable_next_commit_slot = self.durable_next_commit_slot.max(snap_next);
          self.note_known_slot(through);
          let mut cfg_changed = None;
          if let Some(vc) = &snap.voter_cfg
            && vc.cfg_epoch > self.committed_cfg.cfg_epoch
            && vc.validate().is_ok()
          {
            self.install_committed_cfg(vc.clone());
            cfg_changed = Some(vc.clone());
          }
          self.prune_through(through, true, out);
          if let Some(vc) = cfg_changed {
            self.on_committed_config_applied(vc.effective_slot, out);
            out.push(Action::ConfigChanged(vc));
          }
          out.push(Action::SnapshotInstalled(snap));
          check_drain = true;
          check_reconfig = true;
        }
      }
    }
    if check_drain {
      let mut buf = StepBuf::new(self.next_commit_slot);
      self.drain_commit(&mut buf);
      self.flush_step_buf(buf, out);
    }
    if check_reconfig {
      let emitted_persists = out
        .iter()
        .filter(|act| matches!(act, Action::Persist { .. }))
        .count();
      if can_drive_reconfig(emitted_persists) {
        self.try_drive_reconfig(out);
      }
    }
  }

  fn on_committed_config_applied(&mut self, effective_slot: Slot, out: &mut Vec<Action>) {
    if !self.committed_cfg.is_voter(self.self_id) {
      let mut drop_slots: Vec<Slot> = self
        .proposer_map
        .keys()
        .copied()
        .filter(|&s| s >= effective_slot)
        .collect();
      drop_slots.sort_unstable();
      for s in drop_slots {
        if let Some(p) = self.proposer_map.remove(&s) {
          let own_key = p.own_key();
          if self.live_proposals.remove(&own_key).is_some() {
            out.push(Action::Dropped {
              key: own_key,
              slot: Some(s),
              reason: super::types::DropReason::Fenced,
            });
          }
        }
      }
      self.register_map.retain(|&s, _| s < effective_slot);
    }
  }

  pub(super) fn on_propose(
    &mut self,
    payload: Vec<u8>,
    out: &mut Vec<Action>,
  ) -> ConsensusResult<ValueKey> {
    if !self.committed_cfg.is_voter(self.self_id) {
      return Err(ConsensusErr::NotVoter(self.self_id));
    }
    if payload.len() > self.max_payload_byte {
      return Err(ConsensusErr::PayloadTooLarge {
        len: payload.len(),
        max: self.max_payload_byte,
      });
    }
    if ConfigCmd::is_config_payload(&payload) {
      return Err(ConsensusErr::InvalidConfig);
    }
    if self.has_uncommitted_config() {
      return Err(ConsensusErr::ReconfigInProgress);
    }
    let slot = self.next_open_slot();
    self.note_known_slot(slot);
    let seq = self.next_seq;
    self.next_seq = self.next_seq.saturating_add(1);
    let slot_cfg = self.config_at(slot).clone();
    let role = if self.self_id == slot_cfg.preferred_leader() {
      ProposerRole::Leader
    } else {
      ProposerRole::Follower
    };
    let key = ValueKey {
      origin: self.self_id,
      seq,
    };
    let value = Proposal {
      priority: 0,
      key,
      payload,
    };
    let spec = quorum_spec_for(&slot_cfg);
    let proposer =
      SlotProposer::new_with_epoch(spec, slot_cfg.cfg_epoch, role, value, &mut self.rng);
    self.proposer_map.insert(slot, proposer);
    self.live_proposals.insert(key, Some(slot));
    let mut buf = StepBuf::new(self.next_commit_slot);
    buf.dur_rec.push(PersistRecord::Seq {
      next_seq: self.next_seq,
    });
    self.drive_proposer_local(slot, &mut buf);
    self.flush_step_buf(buf, out);
    Ok(key)
  }

  pub(super) fn drive_proposer_local(&mut self, slot: Slot, buf: &mut StepBuf) {
    // Bound loop to guard against degenerate step progression.
    for _ in 0..64 {
      let Some((req_step, self_req)) = self
        .proposer_map
        .get(&slot)
        .and_then(|p| p.request_for(self.self_id).map(|req| (p.step(), req)))
      else {
        break;
      };
      let reg = self.register_map.entry(slot).or_default();
      let changed = reg.record(req_step, self_req);
      let summary = reg.summary();
      if changed {
        buf.dur_rec.push(PersistRecord::Register {
          slot,
          register: reg.clone(),
        });
      }
      let reply = Reply {
        req_step,
        step: summary.step,
        first: summary.first,
        prev_agg: summary.prev_agg,
      };
      let progress = match self.proposer_map.get_mut(&slot) {
        Some(p) => p.on_reply(self.self_id, reply, &mut self.rng),
        None => break,
      };
      match progress {
        Progress::Waiting => {
          if let Some(proposer) = self.proposer_map.get(&slot) {
            self.emit_proposer_req(slot, proposer, &mut buf.gated_env);
          }
          break;
        }
        Progress::Advanced => {
          continue;
        }
        Progress::Decided(chosen) => {
          self.finish_decision(slot, chosen, true, buf);
          break;
        }
      }
    }
  }

  pub(super) fn emit_proposer_req(
    &self,
    slot: Slot,
    proposer: &SlotProposer,
    env_out: &mut Vec<Envelope>,
  ) {
    let step = proposer.step();
    let cfg_epoch = proposer.cfg_epoch();
    for (peer, prop) in proposer.pending_req() {
      if peer == self.self_id {
        continue;
      }
      env_out.push(Envelope {
        from: self.self_id,
        to: peer,
        msg: Msg::RecordReq {
          slot,
          step,
          cfg_epoch,
          proposal: prop,
        },
      });
    }
  }

  fn notify_preempted_if_lost(
    &mut self,
    slot: Slot,
    decided_key: ValueKey,
    pre_act: &mut Vec<Action>,
  ) {
    if let Some(proposer) = self.proposer_map.remove(&slot) {
      let own_key = proposer.own_key();
      if own_key != decided_key && self.live_proposals.remove(&own_key).is_some() {
        pre_act.push(Action::Dropped {
          key: own_key,
          slot: Some(slot),
          reason: super::types::DropReason::Preempted,
        });
      }
      if proposer.is_config_proposal()
        && own_key != decided_key
        && let Some(reconf) = &mut self.reconfig_state
      {
        match reconf.stage {
          ReconfigStage::JointInFlight { slot: s } if s == slot => {
            reconf.stage = ReconfigStage::WaitingCatchup;
          }
          ReconfigStage::FinalizeInFlight { slot: s } if s == slot => {
            reconf.stage = ReconfigStage::JointInFlight {
              slot: self.committed_cfg.effective_slot,
            };
          }
          _ => {}
        }
      }
    }
  }

  pub(super) fn finish_decision(
    &mut self,
    slot: Slot,
    proposal: Proposal,
    from_local_proposer: bool,
    buf: &mut StepBuf,
  ) {
    let was_first_step = self
      .proposer_map
      .get(&slot)
      .is_some_and(|p| p.step() == FIRST_STEP);
    self.notify_preempted_if_lost(slot, proposal.key, &mut buf.pre_act);
    self.register_map.remove(&slot);
    if self.snap_through.is_some_and(|s| slot <= s) {
      return;
    }
    self.note_known_slot(slot);
    let is_new = !self.decided_map.contains_key(&slot);
    if is_new {
      let slot_cfg = self.config_at(slot).clone();
      if from_local_proposer && was_first_step && self.self_id == slot_cfg.preferred_leader() {
        self.fast_path_count = self.fast_path_count.saturating_add(1);
      }
      self.decided_map.insert(slot, proposal.clone());
      buf.dur_rec.push(PersistRecord::Decided {
        slot,
        proposal: proposal.clone(),
      });
      if from_local_proposer {
        let peers = self.broadcast_peer_li(&slot_cfg);
        buf.gated_env.reserve(peers.len());
        for peer in peers {
          buf.gated_env.push(Envelope {
            from: self.self_id,
            to: peer,
            msg: Msg::Decided {
              slot,
              proposal: proposal.clone(),
            },
          });
        }
      }
    }
    self.drain_commit(buf);
  }

  pub(super) fn drain_commit(&mut self, buf: &mut StepBuf) {
    let before = self.next_commit_slot;
    while let Some(prop) = self.decided_map.get(&Slot(self.next_commit_slot)) {
      let slot = Slot(self.next_commit_slot);
      self.next_commit_slot = self.next_commit_slot.saturating_add(1);
      buf
        .pending_commits
        .push((slot, prop.key, prop.payload.clone()));
    }
    if self.next_commit_slot > before {
      buf.scheduled_next_commit = self.next_commit_slot;
      buf.dur_rec.push(PersistRecord::CommitFrontier {
        next_commit_slot: self.next_commit_slot,
      });
    }
  }

  pub(super) fn on_env(&mut self, env: Envelope, out: &mut Vec<Action>) {
    if env.to != self.self_id {
      return;
    }
    match env.msg {
      Msg::RecordReq {
        slot,
        step,
        cfg_epoch,
        proposal,
      } => self.on_record_req(env.from, slot, step, cfg_epoch, proposal, out),
      Msg::RecordReply {
        slot,
        req_step,
        cfg_epoch,
        summary,
      } => {
        let reply = Reply {
          req_step,
          step: summary.step,
          first: summary.first,
          prev_agg: summary.prev_agg,
        };
        self.on_record_reply(env.from, slot, cfg_epoch, reply, out);
      }
      Msg::Decided { slot, proposal } => {
        if !self.comm_peer_contains(env.from) && !self.config_at(slot).is_voter(env.from) {
          return;
        }
        let mut buf = StepBuf::new(self.next_commit_slot);
        self.finish_decision(slot, proposal, false, &mut buf);
        self.flush_step_buf(buf, out);
      }
      Msg::CatchUpReq { from_slot } => {
        if !self.comm_peer_contains(env.from) {
          return;
        }
        self.peer_seen.insert(env.from);
        if let Some(prev) = from_slot.0.checked_sub(1) {
          self.note_peer_committed(env.from, Slot(prev));
        }
        self.on_catch_up_req(env.from, from_slot, out);
        self.try_drive_reconfig(out);
      }
      Msg::CatchUpReply {
        entry_li,
        snap_slot,
      } => {
        if !self.comm_peer_contains(env.from) {
          return;
        }
        self.on_catch_up_reply(env.from, entry_li, snap_slot, out);
      }
      Msg::Heartbeat {
        sender,
        committed_slot,
      } => {
        if sender != env.from || !self.comm_peer_contains(env.from) {
          return;
        }
        self.peer_seen.insert(env.from);
        if let Some(peer_slot) = committed_slot {
          self.note_peer_committed(env.from, peer_slot);
          if peer_slot.0 >= self.next_commit_slot {
            out.push(Action::Send(Envelope {
              from: self.self_id,
              to: env.from,
              msg: Msg::CatchUpReq {
                from_slot: Slot(self.next_commit_slot),
              },
            }));
          }
        }
        self.try_drive_reconfig(out);
      }
    }
  }

  fn note_peer_committed(&mut self, peer: NodeId, slot: Slot) {
    self
      .peer_committed
      .entry(peer)
      .and_modify(|cur| *cur = (*cur).max(slot))
      .or_insert(slot);
  }

  fn on_record_req(
    &mut self,
    from: NodeId,
    slot: Slot,
    step: Step,
    req_cfg_epoch: u64,
    proposal: Proposal,
    out: &mut Vec<Action>,
  ) {
    let slot_cfg = self.config_at(slot);
    if !slot_cfg.is_voter(from) {
      return;
    }
    if req_cfg_epoch < slot_cfg.cfg_epoch {
      return;
    }
    if req_cfg_epoch > slot_cfg.cfg_epoch {
      if self.comm_peer_contains(from) {
        out.push(Action::Send(Envelope {
          from: self.self_id,
          to: from,
          msg: Msg::CatchUpReq {
            from_slot: Slot(self.next_commit_slot),
          },
        }));
      }
      return;
    }
    if let Some(decided) = self.decided_map.get(&slot) {
      let reply_env = Envelope {
        from: self.self_id,
        to: from,
        msg: Msg::Decided {
          slot,
          proposal: decided.clone(),
        },
      };
      if self.unpersisted_slots.contains_key(&slot) {
        self.emit_persist(
          PersistMode::Append,
          Vec::new(),
          vec![reply_env],
          Vec::new(),
          out,
        );
      } else {
        out.push(Action::Send(reply_env));
      }
      return;
    }
    if self.snap_through.is_some_and(|s| slot <= s) {
      out.push(Action::Send(Envelope {
        from: self.self_id,
        to: from,
        msg: Msg::CatchUpReply {
          entry_li: Vec::new(),
          snap_slot: self.snap_through,
        },
      }));
      return;
    }
    if !self.committed_cfg.is_voter(self.self_id) {
      return;
    }
    if step > MAX_STEP || proposal.payload.len() > self.max_payload_byte {
      return;
    }
    if slot.0 >= self.next_commit_slot.saturating_add(MAX_PIPELINE_GAP) {
      return;
    }
    if self.uncommitted_config_slot_below(slot) {
      return;
    }
    if let Some(cmd) = ConfigCmd::decode(&proposal.payload)
      && (self.has_slot_above(slot) || !self.validate_incoming_config_cmd(slot, &cmd))
    {
      return;
    }

    let reg = self.register_map.entry(slot).or_default();
    let changed = reg.record(step, proposal);
    let summary = reg.summary();
    let reply_env = Envelope {
      from: self.self_id,
      to: from,
      msg: Msg::RecordReply {
        slot,
        req_step: step,
        cfg_epoch: req_cfg_epoch,
        summary,
      },
    };
    if changed {
      let record = PersistRecord::Register {
        slot,
        register: reg.clone(),
      };
      self.emit_persist(
        PersistMode::Append,
        vec![record],
        vec![reply_env],
        Vec::new(),
        out,
      );
    } else if self.unpersisted_slots.contains_key(&slot) {
      self.emit_persist(
        PersistMode::Append,
        Vec::new(),
        vec![reply_env],
        Vec::new(),
        out,
      );
    } else {
      out.push(Action::Send(reply_env));
    }
  }

  fn on_record_reply(
    &mut self,
    from: NodeId,
    slot: Slot,
    req_cfg_epoch: u64,
    reply: Reply,
    out: &mut Vec<Action>,
  ) {
    let slot_cfg = self.config_at(slot);
    if !slot_cfg.is_voter(from) || req_cfg_epoch != slot_cfg.cfg_epoch {
      return;
    }
    let progress = match self.proposer_map.get_mut(&slot) {
      Some(p) if p.cfg_epoch() == req_cfg_epoch => p.on_reply(from, reply, &mut self.rng),
      _ => return,
    };
    let mut buf = StepBuf::new(self.next_commit_slot);
    match progress {
      Progress::Waiting => {}
      Progress::Advanced => {
        self.drive_proposer_local(slot, &mut buf);
      }
      Progress::Decided(chosen) => {
        self.finish_decision(slot, chosen, true, &mut buf);
      }
    }
    self.flush_step_buf(buf, out);
  }

  fn on_catch_up_req(&self, from: NodeId, from_slot: Slot, out: &mut Vec<Action>) {
    if self.snap_through.is_some_and(|s| from_slot <= s) {
      out.push(Action::Send(Envelope {
        from: self.self_id,
        to: from,
        msg: Msg::CatchUpReply {
          entry_li: Vec::new(),
          snap_slot: self.snap_through,
        },
      }));
      return;
    }
    let entry_li: Vec<(Slot, Proposal)> = self
      .decided_map
      .range(from_slot..)
      .map(|(&s, p)| (s, p.clone()))
      .collect();
    if entry_li.is_empty() {
      return;
    }
    out.push(Action::Send(Envelope {
      from: self.self_id,
      to: from,
      msg: Msg::CatchUpReply {
        entry_li,
        snap_slot: None,
      },
    }));
  }

  fn on_catch_up_reply(
    &mut self,
    from: NodeId,
    entry_li: Vec<(Slot, Proposal)>,
    snap_slot: Option<Slot>,
    out: &mut Vec<Action>,
  ) {
    if let Some(through) = snap_slot
      && through.0 >= self.next_commit_slot
    {
      out.push(Action::NeedSnapshot {
        peer: from,
        through,
      });
      return;
    }
    let mut buf = StepBuf::new(self.next_commit_slot);
    for (slot, prop) in entry_li {
      if self.snap_through.is_some_and(|s| slot <= s) {
        continue;
      }
      self.note_known_slot(slot);
      self.notify_preempted_if_lost(slot, prop.key, &mut buf.pre_act);
      self.register_map.remove(&slot);
      if let BTreeEntry::Vacant(e) = self.decided_map.entry(slot) {
        e.insert(prop.clone());
        buf.dur_rec.push(PersistRecord::Decided {
          slot,
          proposal: prop,
        });
      }
    }
    self.drain_commit(&mut buf);
    self.flush_step_buf(buf, out);
  }

  pub(super) fn heartbeat_committed_slot(&self) -> Option<Slot> {
    let durable = self.committed_slot()?;
    let min_unpersisted = self.unpersisted_slots.keys().min().copied();
    match min_unpersisted {
      Some(u) if u <= durable => u.0.checked_sub(1).map(Slot),
      _ => Some(durable),
    }
  }

  pub(super) fn on_tick_inner(&mut self, drive_reconfig: bool, out: &mut Vec<Action>) {
    self.tick_now = self.tick_now.saturating_add(1);
    if self.tick_now.is_multiple_of(self.retransmit_tick)
      && self.committed_cfg.is_voter(self.self_id)
    {
      let mut env_li = Vec::new();
      for (&slot, proposer) in &self.proposer_map {
        if self.unpersisted_slots.contains_key(&slot) {
          continue;
        }
        self.emit_proposer_req(slot, proposer, &mut env_li);
      }
      for env in env_li {
        out.push(Action::Send(env));
      }
    }
    if self.tick_now.is_multiple_of(self.heartbeat_tick) {
      let committed = self.heartbeat_committed_slot();
      if committed.is_some()
        || !self.committed_cfg.is_voter(self.self_id)
        || !self.learner_set.is_empty()
      {
        let peers = self.comm_peer_li();
        out.reserve(peers.len());
        for peer in peers {
          out.push(Action::Send(Envelope {
            from: self.self_id,
            to: peer,
            msg: Msg::Heartbeat {
              sender: self.self_id,
              committed_slot: committed,
            },
          }));
        }
      }
    }
    if drive_reconfig {
      self.try_drive_reconfig(out);
    }
  }

  pub(super) fn on_install_snapshot(
    &mut self,
    snap: Snapshot,
    out: &mut Vec<Action>,
  ) -> ConsensusResult<()> {
    if !snap.verify() {
      return Err(ConsensusErr::CorruptSnapshot);
    }
    let min_local = self.next_commit_slot.max(
      self
        .pending_snap_through
        .map_or(0, |s| s.0.saturating_add(1)),
    );
    if snap.through_slot.0 < min_local {
      return Err(ConsensusErr::StaleSnapshot {
        snap_slot: snap.through_slot,
        local_slot: Slot(min_local),
      });
    }
    let target_through = snap.through_slot;
    let target_next = self
      .next_commit_slot
      .max(target_through.0.saturating_add(1));
    self.pending_snap_through = Some(target_through);
    let target_cfg = snap
      .voter_cfg
      .clone()
      .unwrap_or_else(|| self.committed_cfg.clone());
    let records = self.export_checkpoint_with_cfg(
      Some(snap.clone()),
      Some(target_through),
      target_next,
      target_cfg,
    );
    self.emit_persist(
      PersistMode::Replace,
      records,
      Vec::new(),
      vec![PersistEffect::InstallSnapshot(snap)],
      out,
    );
    Ok(())
  }
}
