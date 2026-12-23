//! Sans-IO QuePaxa witness replica state machine.

mod recover;
mod types;

use std::collections::{BTreeMap, btree_map::Entry as BTreeEntry};

use ihash::{HashMap, HashMapExt, HashSet, HashSetExt};
use memento_hash::NodeId;

pub use self::types::{Action, ConsensusCfg, DropReason, Input, MAX_WITNESS_MEMBER};
use self::types::{PendingPersist, PersistEffect, StepBuf};
use crate::{
  durable::{PersistId, PersistMode, PersistRecord, Snapshot},
  error::{ConsensusErr, ConsensusResult},
  msg::{Envelope, Msg},
  proposal::{FIRST_STEP, MAX_STEP, PriorityRng, Proposal, Slot, Step, ValueKey},
  proposer::{Progress, ProposerRole, Reply, SlotProposer},
  register::Register,
};

/// Pure Sans-IO witness group replica driven exclusively by [`Replica::step`].
#[derive(Debug)]
pub struct Replica {
  self_id: NodeId,
  member_li: Vec<NodeId>,
  member_set: HashSet<NodeId>,
  preferred_leader: NodeId,
  retransmit_tick: u64,
  heartbeat_tick: u64,
  max_payload_byte: usize,
  rng: PriorityRng,
  next_seq: u64,
  next_persist_id: u64,
  pending_persist: HashMap<PersistId, PendingPersist>,
  unpersisted_slots: HashMap<Slot, usize>,
  live_proposals: HashMap<ValueKey, Option<Slot>>,
  tick_now: u64,
  next_commit_slot: u64,
  durable_next_commit_slot: u64,
  max_known_slot: Option<u64>,
  snap_through: Option<Slot>,
  pending_snap_through: Option<Slot>,
  register_map: HashMap<Slot, Register>,
  proposer_map: HashMap<Slot, SlotProposer>,
  decided_map: BTreeMap<Slot, Proposal>,
  fast_path_count: u64,
  fenced: bool,
}

impl core::fmt::Debug for PendingPersist {
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    f.debug_struct("PendingPersist")
      .field("slots", &self.slots)
      .field("effect_cnt", &self.effects.len())
      .finish()
  }
}

impl Replica {
  /// Validates `cfg` and constructs a fresh witness replica.
  pub fn new(cfg: ConsensusCfg) -> ConsensusResult<Self> {
    if cfg.retransmit_tick == 0 || cfg.heartbeat_tick == 0 || cfg.max_payload_byte == 0 {
      return Err(ConsensusErr::InvalidConfig);
    }
    if cfg.member_li.is_empty() || cfg.member_li.len() > MAX_WITNESS_MEMBER {
      return Err(ConsensusErr::InvalidMemberSet);
    }
    let mut member_li = cfg.member_li;
    member_li.sort_unstable();
    let mut member_set = HashSet::with_capacity(member_li.len());
    for &id in &member_li {
      if !member_set.insert(id) {
        return Err(ConsensusErr::InvalidMemberSet);
      }
    }
    if !member_set.contains(&cfg.self_id) {
      return Err(ConsensusErr::InvalidMemberSet);
    }
    let preferred_leader = member_li[0];
    Ok(Self {
      self_id: cfg.self_id,
      member_li,
      member_set,
      preferred_leader,
      retransmit_tick: cfg.retransmit_tick,
      heartbeat_tick: cfg.heartbeat_tick,
      max_payload_byte: cfg.max_payload_byte,
      rng: PriorityRng::new(cfg.self_id),
      next_seq: 1,
      next_persist_id: 1,
      pending_persist: HashMap::new(),
      unpersisted_slots: HashMap::new(),
      live_proposals: HashMap::new(),
      tick_now: 0,
      next_commit_slot: 0,
      durable_next_commit_slot: 0,
      max_known_slot: None,
      snap_through: None,
      pending_snap_through: None,
      register_map: HashMap::new(),
      proposer_map: HashMap::new(),
      decided_map: BTreeMap::new(),
      fast_path_count: 0,
      fenced: false,
    })
  }

  /// Returns this replica's identifier.
  #[inline]
  pub const fn self_id(&self) -> NodeId {
    self.self_id
  }

  /// Returns the sorted witness member list.
  #[inline]
  pub fn member_li(&self) -> &[NodeId] {
    &self.member_li
  }

  /// Returns this replica's current logical clock tick.
  #[inline]
  pub const fn tick_now(&self) -> u64 {
    self.tick_now
  }

  /// Returns the majority quorum size.
  #[inline]
  pub const fn quorum(&self) -> usize {
    self.member_li.len() / 2 + 1
  }

  /// Returns the deterministic preferred leader for round-1 fast path.
  #[inline]
  pub const fn preferred_leader(&self) -> NodeId {
    self.preferred_leader
  }

  /// Returns the next uncommitted slot index based on durably committed state.
  #[inline]
  pub const fn next_commit_slot(&self) -> Slot {
    Slot(self.durable_next_commit_slot)
  }

  /// Returns the highest durably and contiguously committed slot, if any.
  #[inline]
  pub const fn committed_slot(&self) -> Option<Slot> {
    if self.durable_next_commit_slot == 0 {
      None
    } else {
      Some(Slot(self.durable_next_commit_slot - 1))
    }
  }

  /// Returns the highest durably compacted snapshot slot, if any.
  #[inline]
  pub const fn snap_through(&self) -> Option<Slot> {
    self.snap_through
  }

  /// Returns the number of slots decided on the round-1 leader fast path.
  #[inline]
  pub const fn fast_path_count(&self) -> u64 {
    self.fast_path_count
  }

  /// Returns `true` when this replica has permanently fenced itself.
  #[inline]
  pub const fn is_fenced(&self) -> bool {
    self.fenced
  }

  /// Returns the maximum allowed proposal payload length in bytes.
  #[inline]
  pub const fn max_payload_byte(&self) -> usize {
    self.max_payload_byte
  }

  /// Returns the next slot index to be attempted by a local proposal.
  #[inline]
  pub fn next_open_slot_hint(&self) -> Slot {
    self.next_open_slot()
  }

  /// Permanently fences this replica and emits [`Action::Dropped`] for unfinished local proposals.
  pub fn fence(&mut self) -> Vec<Action> {
    if self.fenced {
      return Vec::new();
    }
    self.fenced = true;
    self.pending_persist.clear();
    self.unpersisted_slots.clear();
    self.proposer_map.clear();
    let mut dropped: Vec<(ValueKey, Option<Slot>)> = self.live_proposals.drain().collect();
    dropped.sort_unstable_by_key(|(key, _)| *key);
    dropped
      .into_iter()
      .map(|(key, slot)| Action::Dropped {
        key,
        slot,
        reason: DropReason::Fenced,
      })
      .collect()
  }

  /// Prepares an atomic checkpoint through `slot`; memory compaction completes on [`Input::Persisted`].
  pub fn compact_through(
    &mut self,
    slot: Slot,
    state_byte: Vec<u8>,
  ) -> ConsensusResult<(Snapshot, Action)> {
    if self.fenced {
      return Err(ConsensusErr::Fenced);
    }
    if slot.0 >= self.durable_next_commit_slot {
      return Err(ConsensusErr::UncommittedCompact {
        slot,
        next_commit: Slot(self.durable_next_commit_slot),
      });
    }
    let snap = Snapshot::new(slot, state_byte);
    let target_snap = Some(self.snap_through.map_or(slot, |prev| prev.max(slot)));
    if self.pending_snap_through.is_none_or(|prev| slot > prev) {
      self.pending_snap_through = Some(slot);
    }
    let records = self.export_checkpoint_at(Some(snap.clone()), target_snap, self.durable_next_commit_slot);
    let id = self.track_persist(&records, vec![PersistEffect::Compact { through: slot }]);
    let action = Action::Persist {
      id,
      mode: PersistMode::Replace,
      records,
      then: Vec::new(),
    };
    Ok((snap, action))
  }

  /// Admits a local proposal and returns its unique [`ValueKey`] alongside initial actions.
  pub fn propose(&mut self, payload: Vec<u8>) -> ConsensusResult<(ValueKey, Vec<Action>)> {
    if self.fenced {
      return Err(ConsensusErr::Fenced);
    }
    let mut out = Vec::new();
    let key = self.on_propose(payload, &mut out)?;
    Ok((key, out))
  }

  /// Processes one external event and returns ordered side effects to execute.
  pub fn step(&mut self, input: Input) -> ConsensusResult<Vec<Action>> {
    if let Input::StorageFailed = input {
      if self.fenced {
        return Err(ConsensusErr::Fenced);
      }
      return Ok(self.fence());
    }
    if self.fenced {
      return Err(ConsensusErr::Fenced);
    }
    let mut out = Vec::new();
    match input {
      Input::Msg(env) => self.on_env(env, &mut out),
      Input::Tick => self.on_tick(&mut out),
      Input::Propose { payload } => {
        let _ = self.on_propose(payload, &mut out)?;
      }
      Input::InstallSnapshot(snap) => self.on_install_snapshot(snap, &mut out)?,
      Input::Persisted(id) => self.on_persisted(id, &mut out),
      Input::StorageFailed => {}
    }
    Ok(out)
  }

  fn alloc_persist_id(&mut self) -> PersistId {
    let id = PersistId(self.next_persist_id);
    self.next_persist_id = self.next_persist_id.saturating_add(1);
    id
  }

  fn track_persist(&mut self, records: &[PersistRecord], effects: Vec<PersistEffect>) -> PersistId {
    let id = self.alloc_persist_id();
    let mut slots = Vec::new();
    for rec in records {
      let slot = match rec {
        PersistRecord::Register { slot, .. } | PersistRecord::Decided { slot, .. } => *slot,
        _ => continue,
      };
      if !slots.contains(&slot) {
        slots.push(slot);
        *self.unpersisted_slots.entry(slot).or_insert(0) += 1;
      }
    }
    if !slots.is_empty() || !effects.is_empty() {
      self
        .pending_persist
        .insert(id, PendingPersist { slots, effects });
    }
    id
  }

  fn emit_persist(
    &mut self,
    mode: PersistMode,
    records: Vec<PersistRecord>,
    then: Vec<Envelope>,
    effects: Vec<PersistEffect>,
    out: &mut Vec<Action>,
  ) {
    let id = self.track_persist(&records, effects);
    out.push(Action::Persist {
      id,
      mode,
      records,
      then,
    });
  }

  fn flush_step_buf(&mut self, buf: StepBuf, out: &mut Vec<Action>) {
    out.extend(buf.pre_act);
    let has_gated_unpersisted = buf.gated_env.iter().any(|env| match &env.msg {
      Msg::RecordReq { slot, .. } | Msg::Decided { slot, .. } => {
        self.unpersisted_slots.contains_key(slot)
      }
      _ => false,
    });
    let mut effects = Vec::new();
    if !buf.pending_commits.is_empty() {
      effects.push(PersistEffect::Commits {
        entries: buf.pending_commits,
        new_next_commit: buf.scheduled_next_commit,
      });
    }
    if !buf.dur_rec.is_empty() || has_gated_unpersisted || !effects.is_empty() {
      self.emit_persist(
        PersistMode::Append,
        buf.dur_rec,
        buf.gated_env,
        effects,
        out,
      );
    } else {
      for env in buf.gated_env {
        out.push(Action::Send(env));
      }
    }
  }

  fn on_persisted(&mut self, id: PersistId, out: &mut Vec<Action>) {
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
    for effect in pending.effects {
      match effect {
        PersistEffect::Commits {
          entries,
          new_next_commit,
        } => {
          self.durable_next_commit_slot = self.durable_next_commit_slot.max(new_next_commit);
          for (slot, key, payload) in entries {
            self.live_proposals.remove(&key);
            if self.snap_through.is_none_or(|s| slot > s) {
              out.push(Action::Commit { slot, key, payload });
            }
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
          self.prune_through(through, true, out);
          out.push(Action::SnapshotInstalled(snap));
          check_drain = true;
        }
      }
    }
    if check_drain {
      let mut buf = StepBuf::new(self.next_commit_slot);
      self.drain_commit(&mut buf);
      self.flush_step_buf(buf, out);
    }
  }

  #[inline]
  fn note_known_slot(&mut self, slot: Slot) {
    self.max_known_slot = Some(match self.max_known_slot {
      Some(prev) => prev.max(slot.0),
      None => slot.0,
    });
  }

  #[inline]
  fn next_open_slot(&self) -> Slot {
    let next = match self.max_known_slot {
      Some(last) => self.next_commit_slot.max(last.saturating_add(1)),
      None => self.next_commit_slot,
    };
    Slot(next)
  }

  fn on_propose(&mut self, payload: Vec<u8>, out: &mut Vec<Action>) -> ConsensusResult<ValueKey> {
    if payload.len() > self.max_payload_byte {
      return Err(ConsensusErr::PayloadTooLarge {
        len: payload.len(),
        max: self.max_payload_byte,
      });
    }
    let slot = self.next_open_slot();
    self.note_known_slot(slot);
    let seq = self.next_seq;
    self.next_seq = self.next_seq.saturating_add(1);
    let role = if self.self_id == self.preferred_leader {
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
    let proposer = SlotProposer::new(&self.member_li, role, value, &mut self.rng);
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

  fn drive_proposer_local(&mut self, slot: Slot, buf: &mut StepBuf) {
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

  fn emit_proposer_req(&self, slot: Slot, proposer: &SlotProposer, env_out: &mut Vec<Envelope>) {
    let step = proposer.step();
    env_out.reserve(self.member_li.len());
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
          proposal: prop,
        },
      });
    }
  }

  fn notify_preempted_if_lost(&mut self, slot: Slot, decided_key: ValueKey, pre_act: &mut Vec<Action>) {
    if let Some(proposer) = self.proposer_map.remove(&slot) {
      let own_key = proposer.own_key();
      if own_key != decided_key && self.live_proposals.remove(&own_key).is_some() {
        pre_act.push(Action::Dropped {
          key: own_key,
          slot: Some(slot),
          reason: DropReason::Preempted,
        });
      }
    }
  }

  fn finish_decision(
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
      if from_local_proposer && was_first_step && self.self_id == self.preferred_leader {
        self.fast_path_count = self.fast_path_count.saturating_add(1);
      }
      self.decided_map.insert(slot, proposal.clone());
      buf.dur_rec.push(PersistRecord::Decided {
        slot,
        proposal: proposal.clone(),
      });
      if from_local_proposer {
        buf.gated_env.reserve(self.member_li.len());
        for &peer in &self.member_li {
          if peer == self.self_id {
            continue;
          }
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

  fn drain_commit(&mut self, buf: &mut StepBuf) {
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

  fn on_env(&mut self, env: Envelope, out: &mut Vec<Action>) {
    if !self.member_set.contains(&env.from) || env.to != self.self_id {
      return;
    }
    match env.msg {
      Msg::RecordReq {
        slot,
        step,
        proposal,
      } => self.on_record_req(env.from, slot, step, proposal, out),
      Msg::RecordReply {
        slot,
        req_step,
        summary,
      } => {
        let reply = Reply {
          req_step,
          step: summary.step,
          first: summary.first,
          prev_agg: summary.prev_agg,
        };
        self.on_record_reply(env.from, slot, reply, out);
      }
      Msg::Decided { slot, proposal } => {
        let mut buf = StepBuf::new(self.next_commit_slot);
        self.finish_decision(slot, proposal, false, &mut buf);
        self.flush_step_buf(buf, out);
      }
      Msg::CatchUpReq { from_slot } => self.on_catch_up_req(env.from, from_slot, out),
      Msg::CatchUpReply {
        entry_li,
        snap_slot,
      } => self.on_catch_up_reply(env.from, entry_li, snap_slot, out),
      Msg::Heartbeat {
        sender,
        committed_slot,
      } => {
        if sender == env.from
          && let Some(peer_slot) = committed_slot
          && peer_slot.0 >= self.next_commit_slot
        {
          out.push(Action::Send(Envelope {
            from: self.self_id,
            to: env.from,
            msg: Msg::CatchUpReq {
              from_slot: Slot(self.next_commit_slot),
            },
          }));
        }
      }
    }
  }

  fn on_record_req(
    &mut self,
    from: NodeId,
    slot: Slot,
    step: Step,
    proposal: Proposal,
    out: &mut Vec<Action>,
  ) {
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
        self.emit_persist(PersistMode::Append, Vec::new(), vec![reply_env], Vec::new(), out);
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
    if step > MAX_STEP || proposal.payload.len() > self.max_payload_byte {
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
      self.emit_persist(PersistMode::Append, Vec::new(), vec![reply_env], Vec::new(), out);
    } else {
      out.push(Action::Send(reply_env));
    }
  }

  fn on_record_reply(&mut self, from: NodeId, slot: Slot, reply: Reply, out: &mut Vec<Action>) {
    let progress = match self.proposer_map.get_mut(&slot) {
      Some(p) => p.on_reply(from, reply, &mut self.rng),
      None => return,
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

  fn heartbeat_committed_slot(&self) -> Option<Slot> {
    let durable = self.committed_slot()?;
    let min_unpersisted = self.unpersisted_slots.keys().min().copied();
    match min_unpersisted {
      Some(u) if u <= durable => u.0.checked_sub(1).map(Slot),
      _ => Some(durable),
    }
  }

  fn on_tick(&mut self, out: &mut Vec<Action>) {
    self.tick_now = self.tick_now.saturating_add(1);
    if self.tick_now.is_multiple_of(self.retransmit_tick) {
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
    if self.tick_now.is_multiple_of(self.heartbeat_tick)
      && let Some(committed) = self.heartbeat_committed_slot()
    {
      out.reserve(self.member_li.len());
      for &peer in &self.member_li {
        if peer == self.self_id {
          continue;
        }
        out.push(Action::Send(Envelope {
          from: self.self_id,
          to: peer,
          msg: Msg::Heartbeat {
            sender: self.self_id,
            committed_slot: Some(committed),
          },
        }));
      }
    }
  }

  fn on_install_snapshot(&mut self, snap: Snapshot, out: &mut Vec<Action>) -> ConsensusResult<()> {
    if !snap.verify() {
      return Err(ConsensusErr::CorruptSnapshot);
    }
    let min_local = self
      .next_commit_slot
      .max(self.pending_snap_through.map_or(0, |s| s.0.saturating_add(1)));
    if snap.through_slot.0 < min_local {
      return Err(ConsensusErr::StaleSnapshot {
        snap_slot: snap.through_slot,
        local_slot: Slot(min_local),
      });
    }
    let target_through = snap.through_slot;
    let target_next = self.next_commit_slot.max(target_through.0.saturating_add(1));
    self.pending_snap_through = Some(target_through);
    let records = self.export_checkpoint_at(Some(snap.clone()), Some(target_through), target_next);
    self.emit_persist(
      PersistMode::Replace,
      records,
      Vec::new(),
      vec![PersistEffect::InstallSnapshot(snap)],
      out,
    );
    Ok(())
  }

  pub(super) fn prune_through(&mut self, through: Slot, emit_dropped: bool, out: &mut Vec<Action>) {
    if let Some(next_slot) = through.0.checked_add(1) {
      self.decided_map = self.decided_map.split_off(&Slot(next_slot));
    } else {
      self.decided_map.clear();
    }
    self.register_map.retain(|&s, _| s > through);
    let mut dropped_keys = Vec::new();
    self.proposer_map.retain(|&s, p| {
      if s <= through {
        dropped_keys.push((p.own_key(), s));
        false
      } else {
        true
      }
    });
    if emit_dropped {
      let extra: Vec<(ValueKey, Option<Slot>)> = self
        .live_proposals
        .iter()
        .filter_map(|(&k, &slot)| {
          slot
            .filter(|&s| s <= through)
            .map(|s| (k, Some(s)))
        })
        .collect();
      for (key, s) in dropped_keys {
        if self.live_proposals.remove(&key).is_some() {
          out.push(Action::Dropped {
            key,
            slot: Some(s),
            reason: DropReason::SnapshotCovered,
          });
        }
      }
      for (key, slot) in extra {
        if self.live_proposals.remove(&key).is_some() {
          out.push(Action::Dropped {
            key,
            slot,
            reason: DropReason::SnapshotCovered,
          });
        }
      }
    }
  }
}
