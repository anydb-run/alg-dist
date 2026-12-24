//! Voter configuration tracking, catch-up gating, and log-persisted reconfiguration.

use memento_hash::NodeId;

use super::{
  Replica,
  types::{PendingReconfig, ReconfigStage, StepBuf},
};
use crate::{
  config::{ConfigCmd, VoterConfig, VoterPhase, normalize_voter_li, union_sorted},
  error::{ConsensusErr, ConsensusResult},
  msg::{Envelope, Msg},
  proposal::{Proposal, Slot, ValueKey},
  proposer::{ProposerRole, QuorumSpec, SlotProposer},
};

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
    let mut out = self.committed_cfg.voter_li();
    if let Some(reconf) = &self.reconfig_state {
      for &id in &reconf.target_li {
        if out.binary_search(&id).is_err() {
          out.push(id);
        }
      }
    }
    for &id in &self.learner_set {
      if out.binary_search(&id).is_err() {
        out.push(id);
      }
    }
    out.retain(|&id| id != self.self_id);
    out.sort_unstable();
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
    });
    let mut out = Vec::new();
    let slot = self.submit_config_cmd(
      ConfigCmd::Finalize {
        cfg_epoch: self.committed_cfg.cfg_epoch.saturating_add(1),
        new_li,
      },
      &mut out,
    );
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
    if self.committed_cfg.is_joint() || self.reconfig_state.is_some() || self.has_uncommitted_config()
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

  pub(super) fn has_uncommitted_config(&self) -> bool {
    self
      .decided_map
      .iter()
      .any(|(&s, p)| s.0 >= self.durable_next_commit_slot && ConfigCmd::is_config_payload(&p.payload))
      || self.proposer_map.iter().any(|(&s, p)| {
        s.0 >= self.durable_next_commit_slot
          && (p.is_config_proposal()
            || self
              .register_map
              .get(&s)
              .and_then(|r| r.first.as_ref())
              .is_some_and(|prop| ConfigCmd::is_config_payload(&prop.payload)))
      })
      || self.register_map.iter().any(|(&s, r)| {
        s.0 >= self.durable_next_commit_slot
          && (r
            .first
            .as_ref()
            .is_some_and(|prop| ConfigCmd::is_config_payload(&prop.payload))
            || r
              .agg
              .as_ref()
              .is_some_and(|prop| ConfigCmd::is_config_payload(&prop.payload)))
      })
  }

  pub(super) fn uncommitted_config_slot_below(&self, slot: Slot) -> bool {
    self.decided_map.iter().any(|(&s, p)| {
      s < slot && s.0 >= self.durable_next_commit_slot && ConfigCmd::is_config_payload(&p.payload)
    }) || self.register_map.iter().any(|(&s, r)| {
      s < slot
        && s.0 >= self.durable_next_commit_slot
        && (r
          .first
          .as_ref()
          .is_some_and(|prop| ConfigCmd::is_config_payload(&prop.payload))
          || r
            .agg
            .as_ref()
            .is_some_and(|prop| ConfigCmd::is_config_payload(&prop.payload)))
    })
  }

  pub(super) fn has_slot_above(&self, slot: Slot) -> bool {
    self.decided_map.keys().any(|&s| s > slot)
      || self.register_map.keys().any(|&s| s > slot)
      || self.proposer_map.keys().any(|&s| s > slot)
  }

  pub(super) fn validate_incoming_config_cmd(&self, slot: Slot, cmd: &ConfigCmd) -> bool {
    let slot_cfg = self.config_at(slot);
    if cmd.cfg_epoch() != slot_cfg.cfg_epoch.saturating_add(1) {
      return false;
    }
    match (cmd, &slot_cfg.phase) {
      (
        ConfigCmd::Joint { old_li, new_li, .. },
        VoterPhase::Single { voter_li },
      ) => old_li == voter_li && new_li != voter_li,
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
        let slot = self.submit_config_cmd(cmd, out);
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
        let slot = self.submit_config_cmd(cmd, out);
        if let Some(st) = &mut self.reconfig_state {
          st.stage = ReconfigStage::FinalizeInFlight { slot };
        }
      }
      ReconfigStage::FinalizeInFlight { .. } => {}
    }
  }

  fn submit_config_cmd(&mut self, cmd: ConfigCmd, out: &mut Vec<Action>) -> Slot {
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
      payload: cmd.encode(),
    };
    let spec = quorum_spec_for(&slot_cfg);
    let proposer = SlotProposer::new_with_epoch(spec, slot_cfg.cfg_epoch, role, value, &mut self.rng);
    self.proposer_map.insert(slot, proposer);
    let mut buf = StepBuf::new(self.next_commit_slot);
    buf.dur_rec.push(crate::durable::PersistRecord::Seq {
      next_seq: self.next_seq,
    });
    self.drive_proposer_local(slot, &mut buf);
    self.flush_step_buf(buf, out);
    slot
  }

  pub(super) fn apply_committed_config(&mut self, slot: Slot, payload: &[u8]) -> Option<VoterConfig> {
    let cmd = ConfigCmd::decode(payload)?;
    let effective_slot = Slot(slot.0.saturating_add(1));
    if cmd.cfg_epoch() <= self.committed_cfg.cfg_epoch {
      return None;
    }
    let next_cfg = cmd.into_voter_config(effective_slot);
    if next_cfg.validate().is_err() {
      return None;
    }
    self.install_committed_cfg(next_cfg.clone());
    Some(next_cfg)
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
    self.preferred_leader = self.committed_cfg.preferred_leader();
    self.learner_set.retain(|id| !self.member_set.contains(id));

    if let Some(reconf) = &self.reconfig_state {
      match (&reconf.stage, &self.committed_cfg.phase) {
        (ReconfigStage::FinalizeInFlight { .. }, VoterPhase::Single { .. }) => {
          self.reconfig_state = None;
        }
        (ReconfigStage::JointInFlight { .. }, VoterPhase::Single { voter_li })
          if *voter_li == reconf.target_li =>
        {
          self.reconfig_state = None;
        }
        _ => {}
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
    let mut out = slot_cfg.voter_li();
    for &id in &self.learner_set {
      if out.binary_search(&id).is_err() {
        out.push(id);
      }
    }
    if let Some(reconf) = &self.reconfig_state {
      out = union_sorted(&out, &reconf.target_li);
    }
    out.retain(|&id| id != self.self_id);
    out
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

use super::types::Action;
