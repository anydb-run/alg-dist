//! Persistence completion and snapshot installation handlers for [`Replica`].

use super::{
  Replica,
  types::{Action, PersistEffect, StepBuf},
};
use crate::{
  config::ConfigCmd,
  durable::{PersistId, PersistMode, Snapshot},
  error::{ConsensusErr, ConsensusResult},
  proposal::Slot,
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
    let mut cleared_slots = Vec::new();
    for slot in pending.slots {
      if let Some(count) = self.unpersisted_slots.get_mut(&slot) {
        if *count <= 1 {
          self.unpersisted_slots.remove(&slot);
          cleared_slots.push(slot);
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
          for (slot, key, payload) in entries {
            self.live_proposals.remove(&key);
            if let Some(cmd) = ConfigCmd::decode(&payload) {
              if self.snap_through.is_none_or(|s| slot > s)
                && cmd.cfg_epoch() > self.committed_cfg.cfg_epoch
                && !self.validate_incoming_config_cmd(slot, &cmd)
              {
                out.extend(self.fence());
                return;
              }
              match self.apply_committed_config_cmd(slot, cmd) {
                Ok(Some(next_cfg)) => {
                  self.durable_next_commit_slot =
                    self.durable_next_commit_slot.max(slot.0.saturating_add(1));
                  self.on_committed_config_applied(next_cfg.effective_slot, out);
                  if self.snap_through.is_none_or(|s| slot > s) {
                    out.push(Action::ConfigChanged(next_cfg));
                  }
                  check_reconfig = true;
                }
                Ok(None) => {
                  self.durable_next_commit_slot =
                    self.durable_next_commit_slot.max(slot.0.saturating_add(1));
                }
                Err(_) => {
                  out.extend(self.fence());
                  return;
                }
              }
            } else if ConfigCmd::is_noop_payload(&payload) {
              self.durable_next_commit_slot =
                self.durable_next_commit_slot.max(slot.0.saturating_add(1));
              if self.snap_through.is_none_or(|s| slot > s) {
                out.push(Action::Skip { slot });
              }
            } else {
              self.durable_next_commit_slot =
                self.durable_next_commit_slot.max(slot.0.saturating_add(1));
              if self.snap_through.is_none_or(|s| slot > s) {
                out.push(Action::Commit { slot, key, payload });
              }
            }
          }
          self.durable_next_commit_slot = self.durable_next_commit_slot.max(new_next_commit);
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
          let mut cfg_changed = None;
          if let Some(vc) = &snap.voter_cfg {
            if vc.validate().is_err() {
              out.extend(self.fence());
              return;
            }
            if vc.cfg_epoch > self.committed_cfg.cfg_epoch {
              self.install_committed_cfg(vc.clone());
              cfg_changed = Some(vc.clone());
            }
          }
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
    for slot in cleared_slots {
      if !self.fenced && self.pending_gap_slots.remove(&slot) {
        self.drive_gap_slot(slot, out);
      }
    }
    if check_reconfig && !self.fenced {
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
    let is_voter = self.committed_cfg.is_voter(self.self_id);
    let mut drop_slots: Vec<Slot> = self
      .proposer_map
      .iter()
      .filter_map(|(&s, p)| {
        if s >= effective_slot && (!is_voter || p.cfg_epoch() < self.config_at(s).cfg_epoch) {
          Some(s)
        } else {
          None
        }
      })
      .collect();
    drop_slots.sort_unstable();
    for s in drop_slots {
      if let Some(p) = self.proposer_map.remove(&s) {
        let own_key = p.own_key();
        if self.live_proposals.remove(&own_key).is_some() {
          let reason = if is_voter {
            super::types::DropReason::Preempted
          } else {
            super::types::DropReason::Fenced
          };
          out.push(Action::Dropped {
            key: own_key,
            slot: Some(s),
            reason,
          });
        }
      }
    }
    let min_epoch = self.committed_cfg.cfg_epoch;
    self
      .register_map
      .retain(|&s, entry| s < effective_slot || (is_voter && entry.cfg_epoch >= min_epoch));
    self
      .aborted_cfg_slots
      .retain(|&s| s < effective_slot || self.register_map.contains_key(&s));
    self
      .pending_gap_slots
      .retain(|&s| s < effective_slot || self.register_map.contains_key(&s));
  }

  pub(super) fn on_install_snapshot(
    &mut self,
    snap: Snapshot,
    out: &mut Vec<Action>,
  ) -> ConsensusResult<()> {
    if !snap.verify() {
      return Err(ConsensusErr::CorruptSnapshot);
    }
    if snap.voter_cfg.is_none()
      && (self.committed_cfg.cfg_epoch > 0 || self.has_uncommitted_config())
    {
      return Err(ConsensusErr::CorruptSnapshot);
    }
    if let Some(vc) = &snap.voter_cfg
      && (vc.effective_slot > Slot(snap.through_slot.0.saturating_add(1))
        || vc.cfg_epoch < self.committed_cfg.cfg_epoch)
    {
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
    let target_cfg = match &snap.voter_cfg {
      Some(vc) => vc.clone(),
      None => self.committed_cfg.clone(),
    };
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
