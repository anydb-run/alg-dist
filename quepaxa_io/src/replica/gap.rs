//! Gap-slot recovery, stalled pipeline healing, and high-slot reconfiguration backoff.

use memento_hash::NodeId;

use super::{
  Replica,
  types::{Action, MAX_PIPELINE_GAP, ReconfigStage, StepBuf},
};
use crate::{
  config::ConfigCmd,
  durable::PersistRecord,
  msg::{Envelope, Msg},
  proposal::{FIRST_STEP, Proposal, Slot, ValueKey},
  proposer::{CfgFilter, ProposerRole, SlotProposer},
};

impl Replica {
  pub(super) fn max_active_slot(&self) -> Option<Slot> {
    let dec = self.decided_map.last_key_value().map(|(&s, _)| s);
    let reg = self.register_map.keys().copied().max();
    let prop = self.proposer_map.keys().copied().max();
    [dec, reg, prop].into_iter().flatten().max()
  }

  pub(super) fn has_slot_above(&self, slot: Slot) -> bool {
    self.max_active_slot().is_some_and(|max| max > slot)
  }

  pub(super) fn has_decided_above(&self, slot: Slot) -> bool {
    let Some(next) = slot.0.checked_add(1).map(Slot) else {
      return false;
    };
    self.decided_map.range(next..).next().is_some() || self.snap_through.is_some_and(|s| s >= next)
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

  fn slot_has_uncommitted_config(&self, slot: Slot) -> bool {
    self
      .decided_map
      .get(&slot)
      .is_some_and(|p| ConfigCmd::is_config_payload(&p.payload))
      || self
        .register_map
        .get(&slot)
        .is_some_and(|entry| entry.register.contains_config())
      || self
        .proposer_map
        .get(&slot)
        .is_some_and(SlotProposer::is_config_proposal)
  }

  pub(super) fn abort_blocked_reconfig_proposals(&mut self, out: &mut Vec<Action>) {
    if self.fenced {
      return;
    }
    self.refresh_blocked_gap_filters();
    let Some(reconf) = self.reconfig_state.as_ref() else {
      return;
    };
    let blocked_slot = match reconf.stage {
      ReconfigStage::JointInFlight { slot } | ReconfigStage::FinalizeInFlight { slot } => slot,
      ReconfigStage::WaitingCatchup | ReconfigStage::JointCommitted => return,
    };
    if blocked_slot.0 < self.next_commit_slot
      || self.snap_through.is_some_and(|s| blocked_slot <= s)
      || self.decided_map.contains_key(&blocked_slot)
      || !self.has_slot_above(blocked_slot)
    {
      return;
    }
    let can_abort = match self.proposer_map.get(&blocked_slot) {
      Some(p) => p.is_config_proposal() && p.step() == FIRST_STEP,
      None => {
        !self.aborted_cfg_slots.contains(&blocked_slot)
          && self.register_map.get(&blocked_slot).is_some_and(|entry| {
            entry.register.step == FIRST_STEP && entry.register.contains_config()
          })
      }
    };
    if can_abort {
      self.abort_reconfig_at_slot(blocked_slot, out);
    }
  }

  fn refresh_blocked_gap_filters(&mut self) {
    if !self
      .proposer_map
      .values()
      .any(|p| p.is_gap_proposer() && !p.is_config_proposal() && p.step() == FIRST_STEP)
    {
      return;
    }
    let max_active = self.max_active_slot();
    let mut updates = Vec::new();
    for (&slot, proposer) in &self.proposer_map {
      if proposer.is_gap_proposer()
        && !proposer.is_config_proposal()
        && proposer.step() == FIRST_STEP
      {
        let filter = self.gap_cfg_filter_with_max(slot, max_active);
        if filter != CfgFilter::None && proposer.cfg_filter() != filter {
          updates.push((slot, filter));
        }
      }
    }
    for (slot, filter) in updates {
      if let Some(proposer) = self.proposer_map.get_mut(&slot) {
        proposer.set_cfg_filter(filter);
      }
    }
  }

  pub(super) fn abort_reconfig_at_slot(&mut self, blocked_slot: Slot, out: &mut Vec<Action>) {
    if blocked_slot.0 < self.next_commit_slot
      || self.snap_through.is_some_and(|s| blocked_slot <= s)
      || self.decided_map.contains_key(&blocked_slot)
    {
      return;
    }
    self.proposer_map.remove(&blocked_slot);
    if let Some(reconf) = &mut self.reconfig_state {
      match reconf.stage {
        ReconfigStage::JointInFlight { slot } if slot == blocked_slot => {
          reconf.stage = ReconfigStage::WaitingCatchup;
          reconf.drain_deadline_tick = None;
        }
        ReconfigStage::FinalizeInFlight { slot } if slot == blocked_slot => {
          if reconf.auto_finalize {
            reconf.stage = ReconfigStage::JointCommitted;
            reconf.drain_deadline_tick = None;
          } else {
            self.reconfig_state = None;
          }
        }
        _ => {}
      }
    }
    self.aborted_cfg_slots.insert(blocked_slot);
    self.drive_gap_slot(blocked_slot, out);
  }

  pub(super) fn on_higher_slot_reject(
    &mut self,
    from: NodeId,
    rejected_slot: Slot,
    higher_slot: Slot,
    cfg_epoch: u64,
    out: &mut Vec<Action>,
  ) {
    if higher_slot <= rejected_slot
      || rejected_slot.0 < self.next_commit_slot
      || self.snap_through.is_some_and(|s| rejected_slot <= s)
      || self.decided_map.contains_key(&rejected_slot)
    {
      return;
    }
    let slot_cfg = self.config_at(rejected_slot);
    if !slot_cfg.is_voter(from) || cfg_epoch != slot_cfg.cfg_epoch {
      return;
    }
    let should_abort = match self.proposer_map.get(&rejected_slot) {
      Some(p) if p.cfg_epoch() == cfg_epoch && p.is_config_proposal() => p.step() == FIRST_STEP,
      Some(_) => return,
      None => {
        !self.aborted_cfg_slots.contains(&rejected_slot)
          && self.register_map.get(&rejected_slot).is_some_and(|e| {
            e.cfg_epoch == cfg_epoch
              && e.register.contains_config()
              && e.register.step == FIRST_STEP
          })
      }
    };
    if !should_abort {
      return;
    }
    if higher_slot.0 < self.next_commit_slot.saturating_add(MAX_PIPELINE_GAP) {
      self.note_known_slot(higher_slot);
    }
    if self.comm_peer_contains(from) {
      out.push(Action::Send(Envelope {
        from: self.self_id,
        to: from,
        msg: Msg::CatchUpReq {
          from_slot: Slot(self.next_commit_slot),
        },
      }));
    }
    self.abort_reconfig_at_slot(rejected_slot, out);
  }

  pub(super) fn push_higher_slot_reject(
    &self,
    to: NodeId,
    rejected_slot: Slot,
    higher_slot: Slot,
    cfg_epoch: u64,
    out: &mut Vec<Action>,
  ) {
    out.push(Action::Send(Envelope {
      from: self.self_id,
      to,
      msg: Msg::HigherSlotReject {
        rejected_slot,
        higher_slot,
        cfg_epoch,
      },
    }));
  }

  pub(super) fn send_higher_slot_hint(
    &self,
    from: NodeId,
    slot: Slot,
    cfg_epoch: u64,
    out: &mut Vec<Action>,
  ) {
    if self.has_decided_above(slot) {
      self.on_catch_up_req(from, Slot(slot.0.saturating_add(1)), out);
    } else if let Some(hi) = self.lowest_higher_active_slot(slot) {
      self.push_higher_slot_reject(from, slot, hi, cfg_epoch, out);
    }
  }

  fn gap_cfg_filter_with_max(&self, slot: Slot, max_active: Option<Slot>) -> CfgFilter {
    if !max_active.is_some_and(|max| max > slot) && !self.aborted_cfg_slots.contains(&slot) {
      return CfgFilter::None;
    }
    if self.config_at(slot).preferred_leader() == Some(self.self_id)
      && !self.decided_map.contains_key(&slot)
    {
      CfgFilter::SuppressAll
    } else {
      CfgFilter::SuppressFollower
    }
  }

  pub(super) fn gap_cfg_filter(&self, slot: Slot) -> CfgFilter {
    self.gap_cfg_filter_with_max(slot, self.max_active_slot())
  }

  pub(super) fn drive_gap_slot(&mut self, slot: Slot, out: &mut Vec<Action>) {
    if self.fenced
      || !self.committed_cfg.is_voter(self.self_id)
      || slot.0 < self.next_commit_slot
      || self.snap_through.is_some_and(|s| slot <= s)
      || self.decided_map.contains_key(&slot)
      || self.proposer_map.contains_key(&slot)
      || self.uncommitted_config_slot_below(slot)
    {
      return;
    }
    if self.unpersisted_slots.contains_key(&slot) {
      self.pending_gap_slots.insert(slot);
      return;
    }
    self.pending_gap_slots.remove(&slot);
    let existing_non_cfg = self.register_map.get(&slot).and_then(|e| {
      let cands = [&e.register.agg, &e.register.first, &e.register.prev_agg];
      cands
        .into_iter()
        .flatten()
        .find(|p| !ConfigCmd::is_reserved_payload(&p.payload))
        .or_else(|| {
          cands
            .into_iter()
            .flatten()
            .find(|p| !ConfigCmd::is_config_payload(&p.payload))
        })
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
        payload: ConfigCmd::encode_noop(),
      }
    };
    let mut proposer = match self.create_slot_proposer(slot, ProposerRole::Follower, value) {
      Ok(proposer) => proposer,
      Err(_) => {
        out.extend(self.fence());
        return;
      }
    };
    proposer.set_gap_proposer();
    proposer.set_cfg_filter(self.gap_cfg_filter(slot));
    self.proposer_map.insert(slot, proposer);
    self.gap_first_seen.remove(&slot);
    self.drive_proposer_local(slot, &mut buf);
    self.flush_step_buf(buf, out);
  }

  pub(super) fn drive_stalled_gaps(&mut self, out: &mut Vec<Action>) {
    if self.fenced || !self.committed_cfg.is_voter(self.self_id) {
      return;
    }
    let Some(max_active) = self.max_active_slot() else {
      return;
    };
    if max_active.0 < self.next_commit_slot
      || self.has_uncommitted_config_before(Some(Slot(self.next_commit_slot)))
    {
      return;
    }
    let upper = max_active
      .0
      .min(self.next_commit_slot.saturating_add(MAX_PIPELINE_GAP));
    let stall_ticks = self.retransmit_tick.saturating_mul(2);
    let mut to_drive = Vec::new();
    for raw in self.next_commit_slot..=upper {
      let s = Slot(raw);
      if self.decided_map.contains_key(&s)
        || self.proposer_map.contains_key(&s)
        || self.unpersisted_slots.contains_key(&s)
      {
        self.gap_first_seen.remove(&s);
      } else if self.register_map.contains_key(&s) || max_active > s {
        let first_tick = *self.gap_first_seen.entry(s).or_insert(self.tick_now);
        if self.tick_now.saturating_sub(first_tick) > stall_ticks {
          to_drive.push(s);
        }
      }
      if self.slot_has_uncommitted_config(s) {
        self.gap_first_seen.retain(|&g, _| g <= s);
        break;
      }
    }
    for s in to_drive {
      self.drive_gap_slot(s, out);
    }
  }
}
