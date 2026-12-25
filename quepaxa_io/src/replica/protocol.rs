//! Protocol step handlers for proposals, consensus messages, ticks, snapshots, and commits.

use memento_hash::NodeId;

use super::{
  Replica,
  types::{Action, MAX_PIPELINE_GAP, ReconfigStage, RegisterEntry, StepBuf},
};
use crate::{
  config::{ConfigCmd, VoterConfig},
  durable::{PersistMode, PersistRecord},
  error::{ConsensusErr, ConsensusResult},
  msg::{Envelope, Msg},
  proposal::{FIRST_STEP, MAX_STEP, Proposal, Slot, Step, ValueKey},
  proposer::{Progress, ProposerRole, Reply, SlotProposer},
  register::Register,
};

const MAX_CATCHUP_REPLY_BYTES: usize = 256 * 1024;
const MAX_CATCHUP_REPLY_ENTRIES: usize = 256;

impl Replica {
  /// Returns the [`ProposerRole`] that `self` would use if proposing at `slot` under `slot_cfg` (`RL4_03`).
  #[must_use]
  pub fn slot_proposer_role(&self, slot: Slot, slot_cfg: &VoterConfig) -> ProposerRole {
    if slot_cfg.preferred_leader() == Some(self.self_id)
      && !self.register_map.contains_key(&slot)
      && !self.decided_map.contains_key(&slot)
    {
      ProposerRole::Leader
    } else {
      ProposerRole::Follower
    }
  }

  /// Returns the [`ProposerRole`] for `slot` under the governing committed configuration (`RL4_03`).
  #[must_use]
  pub fn proposer_role_for_slot(&self, slot: Slot) -> ProposerRole {
    self.slot_proposer_role(slot, self.config_at(slot))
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
    if ConfigCmd::is_reserved_payload(&payload) {
      return Err(ConsensusErr::InvalidConfig);
    }
    if self.has_uncommitted_config() || self.is_reconfig_draining() {
      return Err(ConsensusErr::ReconfigInProgress);
    }
    let slot = self.next_open_slot();
    self.note_known_slot(slot);
    let seq = self.next_seq;
    self.next_seq = self.next_seq.saturating_add(1);
    let role = self.proposer_role_for_slot(slot);
    let key = ValueKey {
      origin: self.self_id,
      seq,
    };
    let value = Proposal {
      priority: 0,
      key,
      payload,
    };
    let proposer = self.create_slot_proposer(slot, role, value)?;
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
      let Some((req_step, prop_epoch, self_req)) = self.proposer_map.get(&slot).and_then(|p| {
        p.request_for(self.self_id)
          .map(|req| (p.step(), p.cfg_epoch(), req))
      }) else {
        break;
      };
      let entry = self
        .register_map
        .entry(slot)
        .or_insert_with(|| RegisterEntry {
          cfg_epoch: prop_epoch,
          register: Register::default(),
        });
      if entry.cfg_epoch < prop_epoch {
        *entry = RegisterEntry {
          cfg_epoch: prop_epoch,
          register: Register::default(),
        };
      } else if entry.cfg_epoch > prop_epoch {
        break;
      }
      let changed = entry.register.record(req_step, self_req);
      let summary = entry.register.summary();
      if changed {
        buf.dur_rec.push(PersistRecord::Register {
          slot,
          register: entry.register.clone(),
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
    decided_is_config: bool,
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
            if decided_is_config {
              self.reconfig_state = None;
            } else {
              reconf.stage = ReconfigStage::WaitingCatchup;
              reconf.drain_deadline_tick = None;
            }
          }
          ReconfigStage::FinalizeInFlight { slot: s } if s == slot => {
            if decided_is_config {
              self.reconfig_state = None;
            } else {
              reconf.stage = ReconfigStage::JointInFlight {
                slot: self.committed_cfg.effective_slot,
              };
            }
          }
          _ => {}
        }
      }
    }
  }

  /// Inserts one decided slot into `decided_map` & `buf.dur_rec`.
  /// Returns `Ok(true)` if newly inserted, `Ok(false)` if already present with the same key or compacted,
  /// and `Err(())` if a conflicting `ValueKey` already occupies `slot` (must fence).
  fn record_decision(
    &mut self,
    slot: Slot,
    proposal: &Proposal,
    buf: &mut StepBuf,
  ) -> Result<bool, ()> {
    if self.snap_through.is_some_and(|s| slot <= s) {
      return Ok(false);
    }
    if let Some(existing) = self.decided_map.get(&slot) {
      if existing.key != proposal.key {
        return Err(());
      }
      return Ok(false);
    }
    let is_cfg_prop = ConfigCmd::is_config_payload(&proposal.payload);
    self.notify_preempted_if_lost(slot, proposal.key, is_cfg_prop, &mut buf.pre_act);
    self.register_map.remove(&slot);
    self.aborted_cfg_slots.remove(&slot);
    self.pending_gap_slots.remove(&slot);
    self.note_known_slot(slot);
    self.decided_map.insert(slot, proposal.clone());
    buf.dur_rec.push(PersistRecord::Decided {
      slot,
      proposal: proposal.clone(),
    });
    Ok(true)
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
    match self.record_decision(slot, &proposal, buf) {
      Ok(true) => {
        let slot_cfg = self.config_at(slot).clone();
        if from_local_proposer
          && was_first_step
          && slot_cfg.preferred_leader() == Some(self.self_id)
        {
          self.fast_path_count = self.fast_path_count.saturating_add(1);
        }
        if from_local_proposer {
          let peers = self.broadcast_peer_li(&slot_cfg);
          buf.gated_env.reserve(peers.len());
          if let Some((&last_peer, rest_peers)) = peers.split_last() {
            for &peer in rest_peers {
              buf.gated_env.push(Envelope {
                from: self.self_id,
                to: peer,
                msg: Msg::Decided {
                  slot,
                  proposal: proposal.clone(),
                },
              });
            }
            buf.gated_env.push(Envelope {
              from: self.self_id,
              to: last_peer,
              msg: Msg::Decided { slot, proposal },
            });
          }
        }
      }
      Ok(false) => {}
      Err(()) => {
        buf.dur_rec.clear();
        buf.gated_env.clear();
        buf.pending_commits.clear();
        buf.pre_act.extend(self.fence());
        return;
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
      self
        .gap_first_seen
        .retain(|&s, _| s.0 >= self.next_commit_slot);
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
        if (!self.config_at(slot).is_voter(env.from) && !self.committed_cfg.is_voter(env.from))
          || proposal.payload.len() > self.max_payload_byte
        {
          return;
        }
        let mut buf = StepBuf::new(self.next_commit_slot);
        self.finish_decision(slot, proposal, false, &mut buf);
        self.flush_step_buf(buf, out);
        self.abort_blocked_reconfig_proposals(out);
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
      Msg::HigherSlotReject {
        rejected_slot,
        higher_slot,
        cfg_epoch,
      } => {
        self.on_higher_slot_reject(env.from, rejected_slot, higher_slot, cfg_epoch, out);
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
    if !(FIRST_STEP..=MAX_STEP).contains(&step) || proposal.payload.len() > self.max_payload_byte {
      return;
    }
    if slot.0 >= self.next_commit_slot.saturating_add(MAX_PIPELINE_GAP) {
      return;
    }
    if self.uncommitted_config_slot_below(slot) {
      return;
    }
    if let Some(cmd) = ConfigCmd::decode(&proposal.payload) {
      if self.has_slot_above(slot) {
        self.send_higher_slot_hint(from, slot, req_cfg_epoch, out);
        self.drive_gap_slot(slot, out);
        return;
      }
      if !self.validate_incoming_config_cmd(slot, &cmd) {
        if cmd.cfg_epoch() <= self.committed_cfg.cfg_epoch
          && self.committed_cfg.effective_slot.0 > 0
          && self.comm_peer_contains(from)
        {
          self.on_catch_up_req(
            from,
            Slot(self.committed_cfg.effective_slot.0.saturating_sub(1)),
            out,
          );
        }
        return;
      }
    }

    if self
      .register_map
      .get(&slot)
      .is_some_and(|e| e.cfg_epoch > req_cfg_epoch)
    {
      return;
    }
    self.note_known_slot(slot);
    if slot.0 >= self.next_commit_slot
      && !self.decided_map.contains_key(&slot)
      && !self.proposer_map.contains_key(&slot)
    {
      self.gap_first_seen.entry(slot).or_insert(self.tick_now);
    }
    self.abort_blocked_reconfig_proposals(out);
    let entry = self
      .register_map
      .entry(slot)
      .or_insert_with(|| RegisterEntry {
        cfg_epoch: req_cfg_epoch,
        register: Register::default(),
      });
    if entry.cfg_epoch < req_cfg_epoch {
      *entry = RegisterEntry {
        cfg_epoch: req_cfg_epoch,
        register: Register::default(),
      };
    }
    let changed = entry.register.record(step, proposal);
    let summary = entry.register.summary();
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
        register: entry.register.clone(),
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
    let (is_gap_prop, is_cfg_prop, cur_step, suppressed_cfg) = match self.proposer_map.get(&slot) {
      Some(p) if p.cfg_epoch() == req_cfg_epoch => (
        p.is_gap_proposer(),
        p.is_config_proposal(),
        p.step(),
        reply
          .first
          .as_ref()
          .is_some_and(|prop| p.is_suppressed_cfg(prop)),
      ),
      _ => return,
    };
    if reply.req_step != cur_step || reply.step < cur_step {
      return;
    }
    let first_is_cfg = cur_step == FIRST_STEP
      && reply
        .first
        .as_ref()
        .is_some_and(|p| ConfigCmd::is_config_payload(&p.payload));
    if first_is_cfg
      && is_gap_prop
      && !is_cfg_prop
      && reply.step == cur_step
      && !suppressed_cfg
      && self.has_slot_above(slot)
      && let Some(hi) = self.lowest_higher_active_slot(slot)
      && self
        .proposer_map
        .get_mut(&slot)
        .is_some_and(|p| p.mark_higher_hint_sent(from))
    {
      out.push(Action::Send(Envelope {
        from: self.self_id,
        to: from,
        msg: Msg::HigherSlotReject {
          rejected_slot: slot,
          higher_slot: hi,
          cfg_epoch: req_cfg_epoch,
        },
      }));
      return;
    }
    let Some(proposer) = self.proposer_map.get_mut(&slot) else {
      return;
    };
    let progress = proposer.on_reply(from, reply, &mut self.rng);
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

  pub(super) fn on_catch_up_req(&self, from: NodeId, from_slot: Slot, out: &mut Vec<Action>) {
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
    let mut entry_li: Vec<(Slot, Proposal)> = Vec::new();
    let mut total_bytes = 0_usize;
    for (&s, p) in self.decided_map.range(from_slot..) {
      let est = 64_usize.saturating_add(p.payload.len());
      if !entry_li.is_empty()
        && (entry_li.len() >= MAX_CATCHUP_REPLY_ENTRIES
          || total_bytes.saturating_add(est) > MAX_CATCHUP_REPLY_BYTES)
      {
        break;
      }
      total_bytes = total_bytes.saturating_add(est);
      entry_li.push((s, p.clone()));
    }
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
    if let Some(through) = snap_slot {
      if !self.committed_cfg.is_voter(from) {
        return;
      }
      if through.0 >= self.next_commit_slot {
        out.push(Action::NeedSnapshot {
          peer: from,
          through,
        });
      }
      return;
    }
    if entry_li.len() > MAX_CATCHUP_REPLY_ENTRIES {
      return;
    }
    let before_commit = self.next_commit_slot;
    let mut buf = StepBuf::new(self.next_commit_slot);
    for (slot, prop) in entry_li {
      if (!self.config_at(slot).is_voter(from) && !self.committed_cfg.is_voter(from))
        || prop.payload.len() > self.max_payload_byte
      {
        continue;
      }
      if self.record_decision(slot, &prop, &mut buf).is_err() {
        out.extend(self.fence());
        return;
      }
    }
    self.drain_commit(&mut buf);
    if self.next_commit_slot > before_commit
      && self
        .peer_committed
        .get(&from)
        .is_some_and(|&ps| ps.0 >= self.next_commit_slot)
    {
      buf.gated_env.push(Envelope {
        from: self.self_id,
        to: from,
        msg: Msg::CatchUpReq {
          from_slot: Slot(self.next_commit_slot),
        },
      });
    }
    self.flush_step_buf(buf, out);
    self.abort_blocked_reconfig_proposals(out);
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
    self.drive_stalled_gaps(out);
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
}
