//! Crash recovery and checkpoint export for [`Replica`].

use crate::{
  durable::{PersistRecord, Snapshot},
  error::{ConsensusErr, ConsensusResult},
  proposal::Slot,
  replica::{ConsensusCfg, Replica},
};

impl Replica {
  /// Reconstructs a replica from `records` with explicit witness `cfg` and `tick_now` clock.
  pub fn recover(
    cfg: ConsensusCfg,
    records: &[PersistRecord],
    tick_now: u64,
  ) -> ConsensusResult<Self> {
    let mut rep = Self::new(cfg)?;
    rep.tick_now = tick_now;
    for rec in records {
      match rec {
        PersistRecord::Meta {
          member_li,
          tick_now: rec_tick,
          next_seq,
          next_commit_slot,
          snap_through,
        } => {
          let mut sorted = member_li.clone();
          sorted.sort_unstable();
          if sorted != rep.member_li {
            return Err(ConsensusErr::MemberMismatch);
          }
          rep.tick_now = rep.tick_now.max(*rec_tick);
          rep.next_seq = rep.next_seq.max(*next_seq);
          rep.next_commit_slot = rep.next_commit_slot.max(*next_commit_slot);
          if let Some(slot) = *snap_through
            && rep.snap_through.is_none_or(|prev| slot > prev)
          {
            rep.snap_through = Some(slot);
            rep.note_known_slot(slot);
            rep.prune_through(slot, false, &mut Vec::new());
          }
        }
        PersistRecord::Snapshot(snap) => {
          if !snap.verify() {
            return Err(ConsensusErr::CorruptSnapshot);
          }
          let through = snap.through_slot;
          if rep.snap_through.is_none_or(|prev| through > prev) {
            rep.snap_through = Some(through);
          }
          rep.next_commit_slot = rep.next_commit_slot.max(through.0.saturating_add(1));
          rep.note_known_slot(through);
          rep.prune_through(through, false, &mut Vec::new());
        }
        PersistRecord::Register { slot, register } => {
          if rep.snap_through.is_none_or(|s| *slot > s) {
            rep.register_map.insert(*slot, register.clone());
            rep.note_known_slot(*slot);
          }
        }
        PersistRecord::Decided { slot, proposal } => {
          if proposal.key.origin == rep.self_id {
            rep.next_seq = rep.next_seq.max(proposal.key.seq.saturating_add(1));
          }
          if rep.snap_through.is_none_or(|s| *slot > s) {
            rep.register_map.remove(slot);
            rep.decided_map.insert(*slot, proposal.clone());
            rep.note_known_slot(*slot);
          }
        }
        PersistRecord::CommitFrontier { next_commit_slot } => {
          rep.next_commit_slot = rep.next_commit_slot.max(*next_commit_slot);
        }
        PersistRecord::Seq { next_seq } => {
          rep.next_seq = rep.next_seq.max(*next_seq);
        }
      }
    }
    rep.durable_next_commit_slot = rep.next_commit_slot;
    if let Some(last_committed) = rep.next_commit_slot.checked_sub(1) {
      rep.note_known_slot(Slot(last_committed));
    }
    Ok(rep)
  }

  /// Exports a full self-contained checkpoint suitable for atomic replace persistence.
  #[must_use]
  pub fn export_checkpoint(&self, snap: Option<Snapshot>) -> Vec<PersistRecord> {
    self.export_checkpoint_at(snap, self.snap_through, self.durable_next_commit_slot)
  }

  pub(super) fn export_checkpoint_at(
    &self,
    snap: Option<Snapshot>,
    snap_through: Option<Slot>,
    next_commit_slot: u64,
  ) -> Vec<PersistRecord> {
    let mut records = Vec::with_capacity(2 + self.register_map.len() + self.decided_map.len());
    records.push(PersistRecord::Meta {
      member_li: self.member_li.clone(),
      tick_now: self.tick_now,
      next_seq: self.next_seq,
      next_commit_slot,
      snap_through,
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
