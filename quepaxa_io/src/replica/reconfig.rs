//! Voter configuration tracking, catch-up gating, and log-persisted reconfiguration.

use memento_hash::NodeId;

use super::{
  Replica,
  types::{Action, MAX_PIPELINE_GAP, PendingReconfig, ReconfigStage, StepBuf},
};
use crate::{
  config::{ConfigCmd, VoterConfig, VoterPhase, normalize_voter_li},
  durable::PersistRecord,
  error::{ConsensusErr, ConsensusResult},
  msg::{Envelope, Msg},
  proposal::{Proposal, Slot, ValueKey},
  proposer::{ProposerRole, QuorumSpec, SlotProposer},
};

const DRAIN_CATCHUP_GAP: u64 = 4;

impl Replica {
  /// Returns the committed voter configuration currently governing new slots.
  #[inline]
  pub const fn committed_cfg(&self) -> &VoterConfig {
    &self.committed_cfg
  }

  /// Returns `true` when `node` holds voting rights in the committed configuration.
  #[inline]
  #[must_use]
  pub fn is_voter(&self, node: NodeId) -> bool {
    self.committed_cfg.is_voter(node)
  }

  /// Returns `true` when `node` is currently registered as a non-voting catch-up candidate.
  #[inline]
  #[must_use]
  pub fn is_learner(&self, node: NodeId) -> bool {
    self.learner_set.contains(&node)
  }

  /// Returns all peers requiring network communication (voters, pending config voters, and learners).
  #[must_use]
  pub fn comm_peer_li(&self) -> Vec<NodeId> {
    self.collect_peer_li(self.committed_cfg.voter_li())
  }

  fn collect_peer_li(&self, mut out: Vec<NodeId>) -> Vec<NodeId> {
    if let Some(reconf) = &self.reconfig_state {
      out.extend_from_slice(&reconf.target_li);
    }
    out.extend(self.learner_set.iter().copied());
    out.retain(|&id| id != self.self_id);
    out.sort_unstable();
    out.dedup();
    out
  }

  /// Returns the committed [`VoterConfig`] governing `slot`.
  #[must_use]
  pub fn config_at(&self, slot: Slot) -> &VoterConfig {
    let idx = self
      .cfg_history
      .partition_point(|cfg| cfg.effective_slot <= slot);
    if idx == 0 {
      &self.committed_cfg
    } else {
      &self.cfg_history[idx - 1]
    }
  }

  /// Registers `peer` as a non-voting catch-up candidate and emits an initial heartbeat if committed.
  pub fn add_learner(&mut self, peer: NodeId) -> ConsensusResult<Vec<Action>> {
    if self.fenced {
      return Err(ConsensusErr::Fenced);
    }
    if peer == self.self_id || self.committed_cfg.is_voter(peer) {
      return Err(ConsensusErr::InvalidReconfig(
        "candidate must differ from self and active voters",
      ));
    }
    self.learner_set.insert(peer);
    let mut out = Vec::new();
    let committed = self.heartbeat_committed_slot();
    out.push(Action::Send(Envelope {
      from: self.self_id,
      to: peer,
      msg: Msg::Heartbeat {
        sender: self.self_id,
        committed_slot: committed,
      },
    }));
    Ok(out)
  }

  /// Removes a non-voting catch-up candidate when not bound to an active reconfiguration.
  pub fn remove_learner(&mut self, peer: NodeId) -> ConsensusResult<()> {
    if self.fenced {
      return Err(ConsensusErr::Fenced);
    }
    if self.committed_cfg.is_voter(peer)
      || self
        .reconfig_state
        .as_ref()
        .is_some_and(|r| r.candidate_li.contains(&peer))
    {
      return Err(ConsensusErr::ReconfigInProgress);
    }
    self.learner_set.remove(&peer);
    self.peer_committed.remove(&peer);
    self.peer_seen.remove(&peer);
    Ok(())
  }

  /// Initiates a catch-up-gated reconfiguration to `target_voters`, automatically finalizing after `Joint`.
  pub fn begin_reconfig(&mut self, target_voters: Vec<NodeId>) -> ConsensusResult<Vec<Action>> {
    if self.fenced {
      return Err(ConsensusErr::Fenced);
    }
    let (target_li, candidate_li) = self.validate_new_reconfig(target_voters)?;
    for &cand in &candidate_li {
      self.learner_set.insert(cand);
    }
    self.reconfig_state = Some(PendingReconfig {
      target_li,
      candidate_li: candidate_li.clone(),
      auto_finalize: true,
      stage: ReconfigStage::WaitingCatchup,
      drain_deadline_tick: None,
    });
    let mut out = Vec::new();
    let committed = self.heartbeat_committed_slot();
    for cand in candidate_li {
      out.push(Action::Send(Envelope {
        from: self.self_id,
        to: cand,
        msg: Msg::Heartbeat {
          sender: self.self_id,
          committed_slot: committed,
        },
      }));
    }
    self.try_drive_reconfig(&mut out);
    Ok(out)
  }

  /// Proposes `ConfigCmd::Joint` immediately, failing with [`ConsensusErr::CatchupIncomplete`] if any candidate lags.
  pub fn propose_joint(&mut self, target_voters: Vec<NodeId>) -> ConsensusResult<Vec<Action>> {
    if self.fenced {
      return Err(ConsensusErr::Fenced);
    }
    let (target_li, candidate_li) = self.validate_new_reconfig(target_voters)?;
    let gate_slot = self.committed_slot();
    for &cand in &candidate_li {
      if !self.is_candidate_caught_up(cand, gate_slot) {
        return Err(ConsensusErr::CatchupIncomplete(cand));
      }
    }
    if self.has_uncommitted_work() {
      return Err(ConsensusErr::ReconfigInProgress);
    }
    for &cand in &candidate_li {
      self.learner_set.insert(cand);
    }
    self.reconfig_state = Some(PendingReconfig {
      target_li,
      candidate_li,
      auto_finalize: false,
      stage: ReconfigStage::WaitingCatchup,
      drain_deadline_tick: None,
    });
    let mut out = Vec::new();
    self.try_drive_reconfig(&mut out);
    Ok(out)
  }

  /// Finalizes an already-committed `Joint` configuration into `Single { new_li }`.
  pub fn propose_finalize(&mut self) -> ConsensusResult<Vec<Action>> {
    if self.fenced {
      return Err(ConsensusErr::Fenced);
    }
    if !self.committed_cfg.is_voter(self.self_id) {
      return Err(ConsensusErr::NotVoter(self.self_id));
    }
    let VoterPhase::Joint { new_li, .. } = &self.committed_cfg.phase else {
      return Err(ConsensusErr::InvalidReconfig(
        "propose_finalize requires committed Joint phase",
      ));
    };
    if self.has_uncommitted_work() || self.has_uncommitted_config() {
      return Err(ConsensusErr::ReconfigInProgress);
    }
    let new_li = new_li.clone();
    self.reconfig_state = Some(PendingReconfig {
      target_li: new_li.clone(),
      candidate_li: Vec::new(),
      auto_finalize: false,
      stage: ReconfigStage::JointInFlight {
        slot: self.committed_cfg.effective_slot,
      },
      drain_deadline_tick: None,
    });
    let mut out = Vec::new();
    let slot = self.submit_config_cmd(
      ConfigCmd::Finalize {
        cfg_epoch: self.committed_cfg.cfg_epoch.saturating_add(1),
        new_li,
      },
      &mut out,
    )?;
    if let Some(reconf) = &mut self.reconfig_state {
      reconf.stage = ReconfigStage::FinalizeInFlight { slot };
    }
    Ok(out)
  }

  fn validate_new_reconfig(
    &self,
    target_voters: Vec<NodeId>,
  ) -> ConsensusResult<(Vec<NodeId>, Vec<NodeId>)> {
    if !self.committed_cfg.is_voter(self.self_id) {
      return Err(ConsensusErr::NotVoter(self.self_id));
    }
    if self.committed_cfg.is_joint()
      || self.reconfig_state.is_some()
      || self.has_uncommitted_config()
    {
      return Err(ConsensusErr::ReconfigInProgress);
    }
    let target_li = normalize_voter_li(target_voters)?;
    let VoterPhase::Single { voter_li: cur_li } = &self.committed_cfg.phase else {
      return Err(ConsensusErr::ReconfigInProgress);
    };
    if target_li == *cur_li {
      return Err(ConsensusErr::InvalidReconfig(
        "target voter set matches current configuration",
      ));
    }
    let candidate_li: Vec<NodeId> = target_li
      .iter()
      .copied()
      .filter(|id| cur_li.binary_search(id).is_err())
      .collect();
    Ok((target_li, candidate_li))
  }

  pub(super) fn is_candidate_caught_up(&self, cand: NodeId, gate_slot: Option<Slot>) -> bool {
    match gate_slot {
      Some(req) => self.peer_committed.get(&cand).is_some_and(|&s| s >= req),
      None => self.peer_seen.contains(&cand),
    }
  }

  pub(super) fn has_uncommitted_work(&self) -> bool {
    !self.proposer_map.is_empty()
      || !self.unpersisted_slots.is_empty()
      || self.next_commit_slot != self.next_open_slot().0
      || self.durable_next_commit_slot != self.next_commit_slot
  }

  pub(super) fn is_reconfig_draining(&mut self) -> bool {
    let live_gate = self.committed_slot();
    let Some(reconf) = self.reconfig_state.as_mut() else {
      return false;
    };
    if reconf.stage != ReconfigStage::WaitingCatchup {
      return false;
    }
    let within_gap = reconf.candidate_li.iter().all(|&cand| match live_gate {
      Some(req) => self
        .peer_committed
        .get(&cand)
        .is_some_and(|&s| s.0.saturating_add(DRAIN_CATCHUP_GAP) >= req.0),
      None => self.peer_seen.contains(&cand),
    });
    if !within_gap {
      reconf.drain_deadline_tick = None;
      return false;
    }
    let budget = self
      .heartbeat_tick
      .saturating_mul(3)
      .saturating_add(self.retransmit_tick.saturating_mul(2))
      .max(6);
    let deadline = *reconf
      .drain_deadline_tick
      .get_or_insert_with(|| self.tick_now.saturating_add(budget));
    self.tick_now <= deadline
  }

  pub(super) fn has_uncommitted_config(&self) -> bool {
    self.has_uncommitted_config_before(None)
  }

  pub(super) fn uncommitted_config_slot_below(&self, slot: Slot) -> bool {
    self.has_uncommitted_config_before(Some(slot))
  }

  fn has_uncommitted_config_before(&self, end: Option<Slot>) -> bool {
    let start = Slot(self.durable_next_commit_slot);
    if let Some(limit) = end
      && limit <= start
    {
      return false;
    }
    let decided_hit = match end {
      Some(limit) => self
        .decided_map
        .range(start..limit)
        .any(|(_, p)| ConfigCmd::is_config_payload(&p.payload)),
      None => self
        .decided_map
        .range(start..)
        .any(|(_, p)| ConfigCmd::is_config_payload(&p.payload)),
    };
    if decided_hit {
      return true;
    }
    let reg_hit = self.register_map.iter().any(|(&s, entry)| {
      s >= start && end.is_none_or(|limit| s < limit) && entry.register.contains_config()
    });
    if reg_hit {
      return true;
    }
    self
      .proposer_map
      .iter()
      .any(|(&s, p)| s >= start && end.is_none_or(|limit| s < limit) && p.is_config_proposal())
  }

  pub(super) fn has_slot_above(&self, slot: Slot) -> bool {
    let Some(above) = slot.0.checked_add(1).map(Slot) else {
      return false;
    };
    self.decided_map.range(above..).next().is_some()
      || self.register_map.keys().any(|&s| s > slot)
      || self.proposer_map.keys().any(|&s| s > slot)
  }

  pub(super) fn validate_incoming_config_cmd(&self, slot: Slot, cmd: &ConfigCmd) -> bool {
    let slot_cfg = self.config_at(slot);
    if cmd.cfg_epoch() != slot_cfg.cfg_epoch.saturating_add(1) {
      return false;
    }
    match (cmd, &slot_cfg.phase) {
      (ConfigCmd::Joint { old_li, new_li, .. }, VoterPhase::Single { voter_li }) => {
        old_li == voter_li && new_li != voter_li
      }
      (
        ConfigCmd::Finalize { new_li, .. },
        VoterPhase::Joint {
          new_li: joint_new, ..
        },
      ) => new_li == joint_new,
      _ => false,
    }
  }

  pub(super) fn try_drive_reconfig(&mut self, out: &mut Vec<Action>) {
    let Some(reconf) = self.reconfig_state.clone() else {
      return;
    };
    match reconf.stage {
      ReconfigStage::WaitingCatchup => {
        if !self.committed_cfg.is_voter(self.self_id) || self.committed_cfg.is_joint() {
          return;
        }
        let live_gate = self.committed_slot();
        let all_ready = reconf
          .candidate_li
          .iter()
          .all(|&cand| self.is_candidate_caught_up(cand, live_gate));
        if !all_ready || self.has_uncommitted_work() {
          return;
        }
        let VoterPhase::Single { voter_li: old_li } = &self.committed_cfg.phase else {
          return;
        };
        let cmd = ConfigCmd::Joint {
          cfg_epoch: self.committed_cfg.cfg_epoch.saturating_add(1),
          old_li: old_li.clone(),
          new_li: reconf.target_li,
        };
        let Ok(slot) = self.submit_config_cmd(cmd, out) else {
          out.extend(self.fence());
          return;
        };
        if let Some(st) = &mut self.reconfig_state {
          st.stage = ReconfigStage::JointInFlight { slot };
        }
      }
      ReconfigStage::JointInFlight { .. } => {
        if !reconf.auto_finalize {
          return;
        }
        let VoterPhase::Joint { new_li, .. } = &self.committed_cfg.phase else {
          return;
        };
        if !self.committed_cfg.is_voter(self.self_id) || self.has_uncommitted_work() {
          return;
        }
        let cmd = ConfigCmd::Finalize {
          cfg_epoch: self.committed_cfg.cfg_epoch.saturating_add(1),
          new_li: new_li.clone(),
        };
        let Ok(slot) = self.submit_config_cmd(cmd, out) else {
          out.extend(self.fence());
          return;
        };
        if let Some(st) = &mut self.reconfig_state {
          st.stage = ReconfigStage::FinalizeInFlight { slot };
        }
      }
      ReconfigStage::FinalizeInFlight { .. } => {}
    }
  }

  fn submit_config_cmd(&mut self, cmd: ConfigCmd, out: &mut Vec<Action>) -> ConsensusResult<Slot> {
    let slot = self.next_open_slot();
    self.note_known_slot(slot);
    let seq = self.next_seq;
    self.next_seq = self.next_seq.saturating_add(1);
    let slot_cfg = self.config_at(slot);
    let role = self.slot_proposer_role(slot, slot_cfg);
    let key = ValueKey {
      origin: self.self_id,
      seq,
    };
    let value = Proposal {
      priority: 0,
      key,
      payload: cmd.encode(),
    };
    let spec = quorum_spec_for(slot_cfg);
    let proposer =
      SlotProposer::new_with_epoch(spec, slot_cfg.cfg_epoch, role, value, &mut self.rng)?;
    self.proposer_map.insert(slot, proposer);
    let mut buf = StepBuf::new(self.next_commit_slot);
    buf.dur_rec.push(PersistRecord::Seq {
      next_seq: self.next_seq,
    });
    self.drive_proposer_local(slot, &mut buf);
    self.flush_step_buf(buf, out);
    Ok(slot)
  }

  pub(super) fn lowest_higher_active_slot(&self, slot: Slot) -> Option<Slot> {
    let above = slot.0.checked_add(1).map(Slot)?;
    let dec = self.decided_map.range(above..).next().map(|(&s, _)| s);
    let reg = self
      .register_map
      .keys()
      .copied()
      .filter(|&s| s > slot)
      .min();
    let prop = self
      .proposer_map
      .keys()
      .copied()
      .filter(|&s| s > slot)
      .min();
    [dec, reg, prop].into_iter().flatten().min()
  }

  pub(super) fn sanitize_blocked_config_register(&mut self, slot: Slot) -> bool {
    let Some(entry) = self.register_map.get_mut(&slot) else {
      return false;
    };
    if !entry.register.contains_config() {
      return false;
    }
    let is_cfg = |p: &Proposal| ConfigCmd::is_config_payload(&p.payload);
    if entry.register.first.as_ref().is_some_and(is_cfg) {
      entry.register.first = None;
    }
    if entry.register.agg.as_ref().is_some_and(is_cfg) {
      entry.register.agg = None;
    }
    if entry.register.prev_agg.as_ref().is_some_and(is_cfg) {
      entry.register.prev_agg = None;
    }
    if entry.register.first.is_none()
      && entry.register.agg.is_none()
      && entry.register.prev_agg.is_none()
    {
      self.register_map.remove(&slot);
    }
    true
  }

  pub(super) fn abort_blocked_reconfig_proposals(&mut self, out: &mut Vec<Action>) {
    let Some(reconf) = self.reconfig_state.as_mut() else {
      return;
    };
    let blocked_slot = match reconf.stage {
      ReconfigStage::JointInFlight { slot } | ReconfigStage::FinalizeInFlight { slot } => slot,
      ReconfigStage::WaitingCatchup => return,
    };
    if self.decided_map.contains_key(&blocked_slot) || !self.has_slot_above(blocked_slot) {
      return;
    }
    self.proposer_map.remove(&blocked_slot);
    let _ = self.sanitize_blocked_config_register(blocked_slot);
    let effective_slot = self.committed_cfg.effective_slot;
    if let Some(reconf) = &mut self.reconfig_state {
      match reconf.stage {
        ReconfigStage::JointInFlight { .. } => {
          reconf.stage = ReconfigStage::WaitingCatchup;
          reconf.drain_deadline_tick = None;
        }
        ReconfigStage::FinalizeInFlight { .. } => {
          if reconf.auto_finalize {
            reconf.stage = ReconfigStage::JointInFlight {
              slot: effective_slot,
            };
            reconf.drain_deadline_tick = None;
          } else {
            self.reconfig_state = None;
          }
        }
        ReconfigStage::WaitingCatchup => {}
      }
    }
    self.drive_gap_slot(blocked_slot, out);
  }

  pub(super) fn send_higher_slot_hint(&mut self, from: NodeId, slot: Slot, out: &mut Vec<Action>) {
    let next = Slot(slot.0.saturating_add(1));
    let has_decided_above = self.decided_map.range(next..).next().is_some()
      || self.snap_through.is_some_and(|s| s >= next);
    if has_decided_above {
      self.on_catch_up_req(from, next, out);
    } else if let Some(hi) = self.lowest_higher_active_slot(slot) {
      self.drive_gap_slot(hi, out);
      if !self.unpersisted_slots.contains_key(&hi)
        && let Some(proposer) = self.proposer_map.get(&hi)
        && let Some(req) = proposer.request_for(from)
      {
        out.push(Action::Send(Envelope {
          from: self.self_id,
          to: from,
          msg: Msg::RecordReq {
            slot: hi,
            step: proposer.step(),
            cfg_epoch: proposer.cfg_epoch(),
            proposal: req,
          },
        }));
      }
    }
  }

  pub(super) fn drive_gap_slot(&mut self, slot: Slot, out: &mut Vec<Action>) {
    if self.fenced
      || !self.committed_cfg.is_voter(self.self_id)
      || slot.0 < self.next_commit_slot
      || self.snap_through.is_some_and(|s| slot <= s)
      || self.decided_map.contains_key(&slot)
      || self.proposer_map.contains_key(&slot)
      || self.unpersisted_slots.contains_key(&slot)
      || self.uncommitted_config_slot_below(slot)
    {
      return;
    }
    let (slot_cfg_epoch, spec) = {
      let slot_cfg = self.config_at(slot);
      (slot_cfg.cfg_epoch, quorum_spec_for(slot_cfg))
    };
    let existing_non_cfg = self.register_map.get(&slot).and_then(|e| {
      [&e.register.agg, &e.register.first, &e.register.prev_agg]
        .into_iter()
        .flatten()
        .find(|p| !ConfigCmd::is_config_payload(&p.payload))
        .cloned()
    });
    let mut buf = StepBuf::new(self.next_commit_slot);
    let value = if let Some(prop) = existing_non_cfg {
      Proposal {
        priority: 0,
        key: prop.key,
        payload: prop.payload,
      }
    } else {
      let seq = self.next_seq;
      self.next_seq = self.next_seq.saturating_add(1);
      buf.dur_rec.push(PersistRecord::Seq {
        next_seq: self.next_seq,
      });
      Proposal {
        priority: 0,
        key: ValueKey {
          origin: self.self_id,
          seq,
        },
        payload: Vec::new(),
      }
    };
    let Ok(proposer) = SlotProposer::new_with_epoch(
      spec,
      slot_cfg_epoch,
      ProposerRole::Follower,
      value,
      &mut self.rng,
    ) else {
      return;
    };
    self.proposer_map.insert(slot, proposer);
    self.gap_first_seen.remove(&slot);
    self.drive_proposer_local(slot, &mut buf);
    self.flush_step_buf(buf, out);
  }

  pub(super) fn drive_stalled_gaps(&mut self, out: &mut Vec<Action>) {
    if self.fenced || !self.committed_cfg.is_voter(self.self_id) {
      return;
    }
    let Some(max_k) = self.max_known_slot else {
      return;
    };
    if max_k < self.next_commit_slot {
      return;
    }
    let upper = max_k.min(self.next_commit_slot.saturating_add(MAX_PIPELINE_GAP));
    let stall_ticks = self.retransmit_tick.saturating_mul(2);
    let mut to_drive = Vec::new();
    for raw in self.next_commit_slot..=upper {
      let s = Slot(raw);
      if self.decided_map.contains_key(&s)
        || self.proposer_map.contains_key(&s)
        || self.unpersisted_slots.contains_key(&s)
      {
        self.gap_first_seen.remove(&s);
        continue;
      }
      if !(self.register_map.contains_key(&s) || self.has_slot_above(s)) {
        continue;
      }
      let first_tick = *self.gap_first_seen.entry(s).or_insert(self.tick_now);
      if self.tick_now.saturating_sub(first_tick) > stall_ticks {
        to_drive.push(s);
      }
    }
    for s in to_drive {
      self.drive_gap_slot(s, out);
    }
  }

  pub(super) fn apply_committed_config_cmd(
    &mut self,
    slot: Slot,
    cmd: ConfigCmd,
  ) -> ConsensusResult<Option<VoterConfig>> {
    let effective_slot = Slot(slot.0.saturating_add(1));
    if cmd.cfg_epoch() <= self.committed_cfg.cfg_epoch {
      return Ok(None);
    }
    let next_cfg = cmd.into_voter_config(effective_slot);
    next_cfg.validate()?;
    self.install_committed_cfg(next_cfg.clone());
    Ok(Some(next_cfg))
  }

  pub(super) fn install_committed_cfg(&mut self, next_cfg: VoterConfig) {
    if next_cfg.cfg_epoch <= self.committed_cfg.cfg_epoch {
      return;
    }
    self.committed_cfg = next_cfg.clone();
    self.cfg_history.push(next_cfg);
    self.member_li = self.committed_cfg.voter_li();
    self.member_set.clear();
    for &id in &self.member_li {
      self.member_set.insert(id);
    }
    if let Some(leader) = self.committed_cfg.preferred_leader() {
      self.preferred_leader = leader;
    }
    self.learner_set.retain(|id| !self.member_set.contains(id));

    if !self.committed_cfg.is_voter(self.self_id) {
      self.reconfig_state = None;
      self.learner_set.clear();
      return;
    }

    if let Some(reconf) = &self.reconfig_state {
      let clear = match (&reconf.stage, &self.committed_cfg.phase) {
        (_, VoterPhase::Single { .. })
        | (ReconfigStage::WaitingCatchup, VoterPhase::Joint { .. }) => true,
        (ReconfigStage::JointInFlight { .. }, VoterPhase::Joint { new_li, .. }) => {
          *new_li != reconf.target_li
        }
        _ => false,
      };
      if clear {
        self.reconfig_state = None;
      }
    }
  }

  pub(super) fn prune_cfg_history_through(&mut self, through: Slot) {
    let keep_idx = self
      .cfg_history
      .partition_point(|cfg| cfg.effective_slot <= Slot(through.0.saturating_add(1)));
    if keep_idx > 1 {
      self.cfg_history.drain(..keep_idx - 1);
    }
  }

  pub(super) fn comm_peer_contains(&self, node: NodeId) -> bool {
    node != self.self_id
      && (self.member_set.contains(&node)
        || self.learner_set.contains(&node)
        || self
          .reconfig_state
          .as_ref()
          .is_some_and(|r| r.target_li.contains(&node)))
  }

  pub(super) fn broadcast_peer_li(&self, slot_cfg: &VoterConfig) -> Vec<NodeId> {
    self.collect_peer_li(slot_cfg.voter_li())
  }
}

pub(super) fn quorum_spec_for(cfg: &VoterConfig) -> QuorumSpec {
  match &cfg.phase {
    VoterPhase::Single { voter_li } => QuorumSpec::Single(voter_li.clone()),
    VoterPhase::Joint { old_li, new_li } => QuorumSpec::Joint {
      old_li: old_li.clone(),
      new_li: new_li.clone(),
    },
  }
}

impl ConfigCmd {
  pub(crate) const fn cfg_epoch(&self) -> u64 {
    match self {
      Self::Joint { cfg_epoch, .. } | Self::Finalize { cfg_epoch, .. } => *cfg_epoch,
    }
  }
}
