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
  proposal::{FIRST_STEP, Proposal, Slot, Step, ValueKey},
  proposer::{ProposerRole, SlotProposer},
  register::Register,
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
    let Some(reconf) = self.reconfig_state.as_ref() else {
      return;
    };
    let blocked_slot = match reconf.stage {
      ReconfigStage::JointInFlight { slot } | ReconfigStage::FinalizeInFlight { slot } => slot,
      ReconfigStage::WaitingCatchup => return,
    };
    if self.decided_map.contains_key(&blocked_slot) || !self.has_slot_above(blocked_slot) {
      return;
    }
    self.abort_reconfig_at_slot(blocked_slot, out);
  }

  pub(super) fn abort_reconfig_at_slot(&mut self, blocked_slot: Slot, out: &mut Vec<Action>) {
    let cur_step = self
      .proposer_map
      .remove(&blocked_slot)
      .map_or(FIRST_STEP, |p| p.step());
    let effective_slot = self.committed_cfg.effective_slot;
    if let Some(reconf) = &mut self.reconfig_state {
      match reconf.stage {
        ReconfigStage::JointInFlight { slot } if slot == blocked_slot => {
          reconf.stage = ReconfigStage::WaitingCatchup;
          reconf.drain_deadline_tick = None;
        }
        ReconfigStage::FinalizeInFlight { slot } if slot == blocked_slot => {
          if reconf.auto_finalize {
            reconf.stage = ReconfigStage::JointInFlight {
              slot: effective_slot,
            };
            reconf.drain_deadline_tick = None;
          } else {
            self.reconfig_state = None;
          }
        }
        _ => {}
      }
    }
    let bump_step = self
      .register_map
      .get(&blocked_slot)
      .filter(|e| has_active_config_in_step(&e.register))
      .map(|e| next_phase0_step(e.register.step.max(cur_step)));
    self.drive_gap_slot_from_step(blocked_slot, bump_step, out);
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
      || self.snap_through.is_some_and(|s| rejected_slot <= s)
      || self.decided_map.contains_key(&rejected_slot)
    {
      return;
    }
    let slot_cfg = self.config_at(rejected_slot);
    if !slot_cfg.is_voter(from) || cfg_epoch != slot_cfg.cfg_epoch {
      return;
    }
    let Some(proposer) = self.proposer_map.get(&rejected_slot) else {
      return;
    };
    if proposer.cfg_epoch() != cfg_epoch || !proposer.is_config_proposal() {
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
      out.push(Action::Send(Envelope {
        from: self.self_id,
        to: from,
        msg: Msg::HigherSlotReject {
          rejected_slot: slot,
          higher_slot: hi,
          cfg_epoch,
        },
      }));
    }
  }

  pub(super) fn drive_gap_slot(&mut self, slot: Slot, out: &mut Vec<Action>) {
    self.drive_gap_slot_from_step(slot, None, out);
  }

  pub(super) fn drive_gap_slot_from_step(
    &mut self,
    slot: Slot,
    explicit_step: Option<Step>,
    out: &mut Vec<Action>,
  ) {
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
    let start_step = explicit_step.unwrap_or_else(|| {
      if self.has_decided_above(slot)
        && let Some(entry) = self.register_map.get(&slot)
        && has_active_config_in_step(&entry.register)
      {
        next_phase0_step(entry.register.step)
      } else {
        FIRST_STEP
      }
    });
    let existing_non_cfg = if start_step == FIRST_STEP {
      self.register_map.get(&slot).and_then(|e| {
        [&e.register.agg, &e.register.first, &e.register.prev_agg]
          .into_iter()
          .flatten()
          .find(|p| !ConfigCmd::is_config_payload(&p.payload))
          .cloned()
      })
    } else {
      None
    };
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
    let proposer = match self.create_slot_proposer(slot, ProposerRole::Follower, value, start_step)
    {
      Ok(proposer) => proposer,
      Err(_) => {
        out.extend(self.fence());
        return;
      }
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
    let Some(max_active) = self.max_active_slot() else {
      return;
    };
    if max_active.0 < self.next_commit_slot
      || self.has_uncommitted_config_before(Some(Slot(self.next_commit_slot)))
    {
      return;
    }
    let max_k = self
      .max_known_slot
      .map_or(max_active.0, |k| k.max(max_active.0));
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

pub(super) const fn next_phase0_step(step: Step) -> Step {
  let next = (step / 4).saturating_add(1).saturating_mul(4);
  if next < FIRST_STEP { FIRST_STEP } else { next }
}

fn has_active_config_in_step(reg: &Register) -> bool {
  reg
    .first
    .as_ref()
    .is_some_and(|p| ConfigCmd::is_config_payload(&p.payload))
    || reg
      .agg
      .as_ref()
      .is_some_and(|p| ConfigCmd::is_config_payload(&p.payload))
}
