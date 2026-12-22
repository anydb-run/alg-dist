//! Sans-IO QuePaxa witness replica state machine.

mod recover;

use std::collections::{BTreeMap, btree_map::Entry as BTreeEntry};

use ihash::{HashMap, HashMapExt, HashSet, HashSetExt};
use memento_hash::NodeId;

use crate::{
  durable::{PersistId, PersistMode, PersistRecord, Snapshot},
  error::{ConsensusErr, ConsensusResult},
  msg::{Envelope, Msg},
  proposal::{FIRST_STEP, MAX_STEP, PriorityRng, Proposal, Slot, Step, ValueKey},
  proposer::{Progress, ProposerRole, Reply, SlotProposer},
  register::Register,
};

/// Maximum witness group size enforced during configuration validation.
pub const MAX_WITNESS_MEMBER: usize = 15;

/// Configuration for a single witness [`Replica`].
#[derive(Debug, Clone)]
pub struct ConsensusCfg {
  /// Identifier of the local replica.
  pub self_id: NodeId,
  /// Complete witness member list (sorted internally; 1..=15 unique nodes).
  pub member_li: Vec<NodeId>,
  /// Logical ticks between retransmitting unanswered `RecordReq` messages.
  pub retransmit_tick: u64,
  /// Logical ticks between liveness heartbeats.
  pub heartbeat_tick: u64,
  /// Maximum allowed proposal payload length in bytes.
  pub max_payload_byte: usize,
}

/// External event fed into [`Replica::step`].
#[derive(Debug, Clone)]
pub enum Input {
  /// Incoming network envelope from a peer.
  Msg(Envelope),
  /// One discrete scheduler tick.
  Tick,
  /// Local request to replicate an opaque command payload.
  Propose {
    /// Command bytes to replicate.
    payload: Vec<u8>,
  },
  /// Application snapshot fetched from a peer after [`Action::NeedSnapshot`].
  InstallSnapshot(Snapshot),
  /// Durability acknowledgment for an earlier [`Action::Persist`].
  Persisted(PersistId),
}

/// External side effect emitted by [`Replica::step`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
  /// Persist `records` according to `mode`, then send `then`, then emit [`Input::Persisted`].
  Persist {
    /// Completion token to report back via [`Input::Persisted`].
    id: PersistId,
    /// Append incremental records or atomically replace prior durable state.
    mode: PersistMode,
    /// Durable records to persist before releasing `then`.
    records: Vec<PersistRecord>,
    /// Outbound envelopes strictly gated on `records` reaching durable storage.
    then: Vec<Envelope>,
  },
  /// Send an addressed message immediately (no new durability required).
  Send(Envelope),
  /// Apply a contiguously decided slot to the local state machine.
  Commit {
    /// Committed slot index.
    slot: Slot,
    /// Globally unique value key.
    key: ValueKey,
    /// Agreed command payload.
    payload: Vec<u8>,
  },
  /// Fetch a peer's snapshot covering at least `through` and pass it to [`Input::InstallSnapshot`].
  NeedSnapshot {
    /// Peer holding a newer snapshot.
    peer: NodeId,
    /// Minimum snapshot coverage slot.
    through: Slot,
  },
}

struct StepBuf {
  dur_rec: Vec<PersistRecord>,
  gated_env: Vec<Envelope>,
  commit_li: Vec<Action>,
}

impl StepBuf {
  fn new() -> Self {
    Self {
      dur_rec: Vec::new(),
      gated_env: Vec::new(),
      commit_li: Vec::new(),
    }
  }
}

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
  pending_persist: HashMap<PersistId, Vec<Slot>>,
  unpersisted_slots: HashMap<Slot, usize>,
  tick_now: u64,
  next_commit_slot: u64,
  max_known_slot: Option<u64>,
  snap_through: Option<Slot>,
  register_map: HashMap<Slot, Register>,
  proposer_map: HashMap<Slot, SlotProposer>,
  decided_map: BTreeMap<Slot, Proposal>,
  fast_path_count: u64,
  fenced: bool,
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
      tick_now: 0,
      next_commit_slot: 0,
      max_known_slot: None,
      snap_through: None,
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

  /// Returns the next slot index to emit as [`Action::Commit`].
  #[inline]
  pub const fn next_commit_slot(&self) -> Slot {
    Slot(self.next_commit_slot)
  }

  /// Returns the highest contiguously committed slot, if any.
  #[inline]
  pub const fn committed_slot(&self) -> Option<Slot> {
    if self.next_commit_slot == 0 {
      None
    } else {
      Some(Slot(self.next_commit_slot - 1))
    }
  }

  /// Returns the highest compacted snapshot slot, if any.
  #[inline]
  pub const fn snap_through(&self) -> Option<Slot> {
    self.snap_through
  }

  /// Returns the number of slots decided on the round-1 leader fast path.
  #[inline]
  pub const fn fast_path_count(&self) -> u64 {
    self.fast_path_count
  }

  /// Records a snapshot through `slot`, pruning older entries and returning the atomic replace action.
  pub fn compact_through(
    &mut self,
    slot: Slot,
    state_byte: Vec<u8>,
  ) -> ConsensusResult<(Snapshot, Action)> {
    if slot.0 >= self.next_commit_slot {
      return Err(ConsensusErr::UncommittedCompact {
        slot,
        next_commit: Slot(self.next_commit_slot),
      });
    }
    let snap = Snapshot::new(slot, state_byte);
    if self.snap_through.is_none_or(|prev| slot > prev) {
      self.snap_through = Some(slot);
      self.prune_through(slot);
    }
    let records = self.export_checkpoint(Some(snap.clone()));
    let id = self.track_persist(&records);
    let action = Action::Persist {
      id,
      mode: PersistMode::Replace,
      records,
      then: Vec::new(),
    };
    Ok((snap, action))
  }

  /// Processes one external event and returns ordered side effects to execute.
  pub fn step(&mut self, input: Input) -> ConsensusResult<Vec<Action>> {
    if self.fenced {
      return Err(ConsensusErr::Fenced);
    }
    let mut out = Vec::new();
    match input {
      Input::Msg(env) => self.on_env(env, &mut out),
      Input::Tick => self.on_tick(&mut out),
      Input::Propose { payload } => self.on_propose(payload, &mut out)?,
      Input::InstallSnapshot(snap) => self.on_install_snapshot(snap, &mut out)?,
      Input::Persisted(id) => self.on_persisted(id),
    }
    Ok(out)
  }

  fn alloc_persist_id(&mut self) -> PersistId {
    let id = PersistId(self.next_persist_id);
    self.next_persist_id = self.next_persist_id.saturating_add(1);
    id
  }

  fn track_persist(&mut self, records: &[PersistRecord]) -> PersistId {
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
    if !slots.is_empty() {
      self.pending_persist.insert(id, slots);
    }
    id
  }

  fn emit_persist(
    &mut self,
    mode: PersistMode,
    records: Vec<PersistRecord>,
    then: Vec<Envelope>,
    out: &mut Vec<Action>,
  ) {
    let id = self.track_persist(&records);
    out.push(Action::Persist {
      id,
      mode,
      records,
      then,
    });
  }

  fn flush_step_buf(&mut self, buf: StepBuf, out: &mut Vec<Action>) {
    let has_gated_unpersisted = buf.gated_env.iter().any(|env| match &env.msg {
      Msg::RecordReq { slot, .. } | Msg::Decided { slot, .. } => {
        self.unpersisted_slots.contains_key(slot)
      }
      _ => false,
    });
    if !buf.dur_rec.is_empty() || has_gated_unpersisted {
      self.emit_persist(PersistMode::Append, buf.dur_rec, buf.gated_env, out);
    } else {
      for env in buf.gated_env {
        out.push(Action::Send(env));
      }
    }
    out.extend(buf.commit_li);
  }

  fn on_persisted(&mut self, id: PersistId) {
    let Some(slots) = self.pending_persist.remove(&id) else {
      return;
    };
    for slot in slots {
      if let Some(count) = self.unpersisted_slots.get_mut(&slot) {
        if *count <= 1 {
          self.unpersisted_slots.remove(&slot);
        } else {
          *count -= 1;
        }
      }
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

  fn on_propose(&mut self, payload: Vec<u8>, out: &mut Vec<Action>) -> ConsensusResult<()> {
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
    let value = Proposal {
      priority: 0,
      key: ValueKey {
        origin: self.self_id,
        seq,
      },
      payload,
    };
    let proposer = SlotProposer::new(&self.member_li, role, value, &mut self.rng);
    self.proposer_map.insert(slot, proposer);
    let mut buf = StepBuf::new();
    buf.dur_rec.push(PersistRecord::Seq {
      next_seq: self.next_seq,
    });
    self.drive_proposer_local(slot, &mut buf);
    self.flush_step_buf(buf, out);
    Ok(())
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
    self.proposer_map.remove(&slot);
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
      buf.commit_li.push(Action::Commit {
        slot,
        key: prop.key,
        payload: prop.payload.clone(),
      });
    }
    if self.next_commit_slot > before {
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
        let mut buf = StepBuf::new();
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
        self.emit_persist(PersistMode::Append, Vec::new(), vec![reply_env], out);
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
      self.emit_persist(PersistMode::Append, vec![record], vec![reply_env], out);
    } else if self.unpersisted_slots.contains_key(&slot) {
      self.emit_persist(PersistMode::Append, Vec::new(), vec![reply_env], out);
    } else {
      out.push(Action::Send(reply_env));
    }
  }

  fn on_record_reply(&mut self, from: NodeId, slot: Slot, reply: Reply, out: &mut Vec<Action>) {
    let progress = match self.proposer_map.get_mut(&slot) {
      Some(p) => p.on_reply(from, reply, &mut self.rng),
      None => return,
    };
    let mut buf = StepBuf::new();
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
    let mut buf = StepBuf::new();
    for (slot, prop) in entry_li {
      if self.snap_through.is_some_and(|s| slot <= s) {
        continue;
      }
      self.note_known_slot(slot);
      self.proposer_map.remove(&slot);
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
      && let Some(committed) = self.committed_slot()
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
    if snap.through_slot.0 < self.next_commit_slot {
      return Err(ConsensusErr::StaleSnapshot {
        snap_slot: snap.through_slot,
        local_slot: Slot(self.next_commit_slot),
      });
    }
    self.snap_through = Some(snap.through_slot);
    self.next_commit_slot = snap.through_slot.0.saturating_add(1);
    self.note_known_slot(snap.through_slot);
    self.prune_through(snap.through_slot);
    let records = self.export_checkpoint(Some(snap));
    self.emit_persist(PersistMode::Replace, records, Vec::new(), out);
    let mut buf = StepBuf::new();
    self.drain_commit(&mut buf);
    self.flush_step_buf(buf, out);
    Ok(())
  }

  fn prune_through(&mut self, through: Slot) {
    if let Some(next_slot) = through.0.checked_add(1) {
      self.decided_map = self.decided_map.split_off(&Slot(next_slot));
    } else {
      self.decided_map.clear();
    }
    self.register_map.retain(|&s, _| s > through);
    self.proposer_map.retain(|&s, _| s > through);
  }
}
