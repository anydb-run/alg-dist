//! Crash recovery and checkpoint export for [`Replica`].

use crate::{
  config::VoterConfig,
  durable::{PersistRecord, Snapshot},
  error::{ConsensusErr, ConsensusResult},
  proposal::Slot,
  replica::{ConsensusCfg, Replica},
};

impl Replica {
  /// Reconstructs a voting replica from `records` with explicit genesis `cfg` and `tick_now` clock.
  pub fn recover(
    cfg: ConsensusCfg,
    records: &[PersistRecord],
    tick_now: u64,
  ) -> ConsensusResult<Self> {
    let mut rep = Self::new(cfg)?;
    rep.replay_records(records, tick_now)?;
    Ok(rep)
  }

  /// Reconstructs a learner/candidate replica from `records` with explicit cluster `cfg` and `tick_now` clock.
  pub fn recover_learner(
    cfg: ConsensusCfg,
    records: &[PersistRecord],
    tick_now: u64,
  ) -> ConsensusResult<Self> {
    let mut rep = Self::new_learner(cfg)?;
    rep.replay_records(records, tick_now)?;
    Ok(rep)
  }

  fn replay_records(&mut self, records: &[PersistRecord], tick_now: u64) -> ConsensusResult<()> {
    self.tick_now = tick_now;
    let mut meta_snap_through: Option<Option<Slot>> = None;
    let mut snap_through_seen: Option<Slot> = None;
    for rec in records {
      match rec {
        PersistRecord::Meta {
          member_li,
          tick_now: rec_tick,
          next_seq,
          next_commit_slot,
          snap_through,
          voter_cfg,
        } => {
          let mut sorted = member_li.clone();
          sorted.sort_unstable();
          let matches_initial = sorted == self.initial_voter_li;
          let matches_committed = voter_cfg
            .as_ref()
            .is_some_and(|vc| vc.voter_li() == self.initial_voter_li);
          if !matches_initial && !matches_committed {
            return Err(ConsensusErr::MemberMismatch);
          }
          if let Some(vc) = voter_cfg {
            vc.validate()?;
            self.install_committed_cfg(vc.clone());
          }
          self.tick_now = self.tick_now.max(*rec_tick);
          self.next_seq = self.next_seq.max(*next_seq);
          self.next_commit_slot = self.next_commit_slot.max(*next_commit_slot);
          meta_snap_through = Some(*snap_through);
          if let Some(slot) = *snap_through
            && self.snap_through.is_none_or(|prev| slot > prev)
          {
            self.snap_through = Some(slot);
            self.note_known_slot(slot);
            self.prune_through(slot, false, &mut Vec::new());
          }
        }
        PersistRecord::Snapshot(snap) => {
          if !snap.verify() {
            return Err(ConsensusErr::CorruptSnapshot);
          }
          let through = snap.through_slot;
          snap_through_seen = Some(snap_through_seen.map_or(through, |prev| prev.max(through)));
          if let Some(vc) = &snap.voter_cfg {
            self.install_committed_cfg(vc.clone());
          }
          if self.snap_through.is_none_or(|prev| through > prev) {
            self.snap_through = Some(through);
          }
          self.next_commit_slot = self.next_commit_slot.max(through.0.saturating_add(1));
          self.note_known_slot(through);
          self.prune_through(through, false, &mut Vec::new());
        }
        PersistRecord::Register { slot, register } => {
          if self.snap_through.is_none_or(|s| *slot > s) {
            self.register_map.insert(*slot, register.clone());
            self.note_known_slot(*slot);
          }
        }
        PersistRecord::Decided { slot, proposal } => {
          if proposal.key.origin == self.self_id {
            self.next_seq = self.next_seq.max(proposal.key.seq.saturating_add(1));
          }
          if self.snap_through.is_none_or(|s| *slot > s) {
            self.register_map.remove(slot);
            self.decided_map.insert(*slot, proposal.clone());
            self.note_known_slot(*slot);
          }
        }
        PersistRecord::CommitFrontier { next_commit_slot } => {
          self.next_commit_slot = self.next_commit_slot.max(*next_commit_slot);
        }
        PersistRecord::Seq { next_seq } => {
          self.next_seq = self.next_seq.max(*next_seq);
        }
      }
    }
    match (meta_snap_through, snap_through_seen) {
      (Some(meta_st), snap_st) if meta_st != snap_st => {
        return Err(ConsensusErr::SnapshotMetaMismatch {
          meta_through: meta_st,
          snap_through: snap_st,
        });
      }
      (None, Some(s)) => {
        return Err(ConsensusErr::SnapshotMetaMismatch {
          meta_through: None,
          snap_through: Some(s),
        });
      }
      _ => {}
    }
    self.durable_next_commit_slot = self.next_commit_slot;
    if let Some(last_committed) = self.next_commit_slot.checked_sub(1) {
      self.note_known_slot(Slot(last_committed));
    }
    let committed_cfg_entries: Vec<(Slot, Vec<u8>)> = self
      .decided_map
      .iter()
      .filter(|(s, _)| s.0 < self.durable_next_commit_slot)
      .map(|(&s, p)| (s, p.payload.clone()))
      .collect();
    for (slot, payload) in committed_cfg_entries {
      if let Some(cmd) = crate::config::ConfigCmd::decode(&payload)
        && cmd.cfg_epoch() > self.committed_cfg.cfg_epoch
      {
        if !self.validate_incoming_config_cmd(slot, &cmd) {
          return Err(ConsensusErr::MemberMismatch);
        }
        let _ = self.apply_committed_config(slot, &payload);
      }
    }
    Ok(())
  }

  /// Exports a full self-contained checkpoint suitable for atomic replace persistence.
  #[must_use]
  pub fn export_checkpoint(&self, snap: Option<Snapshot>) -> Vec<PersistRecord> {
    self.export_checkpoint_with_cfg(
      snap,
      self.snap_through,
      self.durable_next_commit_slot,
      self.committed_cfg.clone(),
    )
  }

  pub(super) fn export_checkpoint_with_cfg(
    &self,
    snap: Option<Snapshot>,
    snap_through: Option<Slot>,
    next_commit_slot: u64,
    voter_cfg: VoterConfig,
  ) -> Vec<PersistRecord> {
    let mut records = Vec::with_capacity(2 + self.register_map.len() + self.decided_map.len());
    records.push(PersistRecord::Meta {
      member_li: self.initial_voter_li.clone(),
      tick_now: self.tick_now,
      next_seq: self.next_seq,
      next_commit_slot,
      snap_through,
      voter_cfg: Some(voter_cfg),
    });
    if let Some(s) = snap {
      records.push(PersistRecord::Snapshot(s));
    }
    let mut reg_slots: Vec<Slot> = self
      .register_map
      .keys()
      .copied()
      .filter(|&slot| snap_through.is_none_or(|s| slot > s))
      .collect();
    reg_slots.sort_unstable();
    for slot in reg_slots {
      if let Some(reg) = self.register_map.get(&slot) {
        records.push(PersistRecord::Register {
          slot,
          register: reg.clone(),
        });
      }
    }
    for (&slot, proposal) in &self.decided_map {
      if snap_through.is_some_and(|s| slot <= s) {
        continue;
      }
      records.push(PersistRecord::Decided {
        slot,
        proposal: proposal.clone(),
      });
    }
    records
  }
}
