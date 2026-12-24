//! Per-slot QuePaxa proposer state machine (Algorithm 4).

use memento_hash::NodeId;

use crate::{
  config::union_sorted,
  proposal::{FIRST_STEP, LEADER_PRIORITY, MAX_STEP, PriorityRng, Proposal, Step, ValueKey},
};

const INLINE_PEER_CAP: usize = 15;

/// Recorder answer paired with the request step it answered.
#[derive(Debug, Clone)]
pub struct Reply {
  /// Step of the proposer request being answered.
  pub req_step: Step,
  /// Recorder's current step.
  pub step: Step,
  /// Recorder's first value at `step`.
  pub first: Option<Proposal>,
  /// Recorder's previous-step aggregate.
  pub prev_agg: Option<Proposal>,
}

/// Transition reported by [`SlotProposer::on_reply`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Progress {
  /// Waiting for more replies in the current step.
  Waiting,
  /// Moved to a higher step; send unanswered requests to peers.
  Advanced,
  /// Reached consensus on the contained proposal.
  Decided(Proposal),
}

/// Quorum rule governing a single [`SlotProposer`] instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuorumSpec {
  /// Standard single-set majority quorum over sorted unique `peer_li`.
  Single(Vec<NodeId>),
  /// Intersecting dual-majority quorum over `old_li` and `new_li`.
  Joint {
    /// Outgoing voter set (sorted, deduplicated).
    old_li: Vec<NodeId>,
    /// Incoming voter set (sorted, deduplicated).
    new_li: Vec<NodeId>,
  },
}

impl From<&[NodeId]> for QuorumSpec {
  fn from(src: &[NodeId]) -> Self {
    Self::Single(src.to_vec())
  }
}

impl From<&Vec<NodeId>> for QuorumSpec {
  fn from(src: &Vec<NodeId>) -> Self {
    Self::Single(src.clone())
  }
}

impl From<Vec<NodeId>> for QuorumSpec {
  fn from(src: Vec<NodeId>) -> Self {
    Self::Single(src)
  }
}
/// Whether a proposer may use [`LEADER_PRIORITY`] at [`FIRST_STEP`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProposerRole {
  /// Preferred leader for the slot.
  Leader,
  /// Non-leader proposer using randomized priorities.
  Follower,
}

#[derive(Debug, Clone)]
enum PeerBuf {
  Inline {
    buf: [NodeId; INLINE_PEER_CAP],
    len: u8,
  },
  Heap(Vec<NodeId>),
}

impl PeerBuf {
  fn from_slice(src: &[NodeId]) -> Self {
    if src.len() <= INLINE_PEER_CAP {
      let mut buf = [NodeId(0); INLINE_PEER_CAP];
      buf[..src.len()].copy_from_slice(src);
      Self::Inline {
        buf,
        len: src.len() as u8,
      }
    } else {
      Self::Heap(src.to_vec())
    }
  }

  #[inline]
  fn as_slice(&self) -> &[NodeId] {
    match self {
      Self::Inline { buf, len } => &buf[..usize::from(*len)],
      Self::Heap(vec) => vec.as_slice(),
    }
  }
}

#[derive(Debug, Clone)]
enum PriorityBuf {
  Inline([u64; INLINE_PEER_CAP]),
  Heap(Vec<u64>),
}

impl PriorityBuf {
  fn new(n: usize) -> Self {
    if n <= INLINE_PEER_CAP {
      Self::Inline([0; INLINE_PEER_CAP])
    } else {
      Self::Heap(vec![0; n])
    }
  }

  #[inline]
  fn as_mut_slice(&mut self, n: usize) -> &mut [u64] {
    match self {
      Self::Inline(buf) => &mut buf[..n],
      Self::Heap(vec) => vec.as_mut_slice(),
    }
  }

  #[inline]
  fn get(&self, idx: usize) -> Option<u64> {
    match self {
      Self::Inline(buf) => buf.get(idx).copied(),
      Self::Heap(vec) => vec.get(idx).copied(),
    }
  }
}

#[derive(Debug, Clone)]
enum ReplyMask {
  Bits(u64),
  Vec(Vec<bool>),
}

impl ReplyMask {
  fn new(n: usize) -> Self {
    if n <= 64 {
      Self::Bits(0)
    } else {
      Self::Vec(vec![false; n])
    }
  }

  #[inline]
  fn clear(&mut self) {
    match self {
      Self::Bits(mask) => *mask = 0,
      Self::Vec(vec) => vec.fill(false),
    }
  }

  #[inline]
  fn is_set(&self, idx: usize) -> bool {
    match self {
      Self::Bits(mask) => idx < 64 && (*mask & (1u64 << idx)) != 0,
      Self::Vec(vec) => vec.get(idx).copied().unwrap_or(false),
    }
  }

  #[inline]
  fn insert(&mut self, idx: usize) -> bool {
    match self {
      Self::Bits(mask) => {
        if idx >= 64 {
          return false;
        }
        let bit = 1u64 << idx;
        let was_unset = (*mask & bit) == 0;
        *mask |= bit;
        was_unset
      }
      Self::Vec(vec) => {
        let Some(slot) = vec.get_mut(idx) else {
          return false;
        };
        let was_unset = !*slot;
        *slot = true;
        was_unset
      }
    }
  }
  #[inline]
  fn count_masked(&self, group_mask: u64, group_vec: &[bool]) -> usize {
    match self {
      Self::Bits(mask) => (*mask & group_mask).count_ones() as usize,
      Self::Vec(vec) => vec
        .iter()
        .zip(group_vec.iter())
        .filter(|(replied, in_grp)| **replied && **in_grp)
        .count(),
    }
  }
}

fn build_group_mask(all_peers: &[NodeId], group: &[NodeId]) -> (u64, Vec<bool>) {
  let mut mask = 0u64;
  let mut vec = if all_peers.len() > 64 {
    vec![false; all_peers.len()]
  } else {
    Vec::new()
  };
  for (idx, id) in all_peers.iter().enumerate() {
    if group.contains(id) {
      if idx < 64 {
        mask |= 1u64 << idx;
      }
      if let Some(slot) = vec.get_mut(idx) {
        *slot = true;
      }
    }
  }
  (mask, vec)
}

/// Stateless-on-disk proposer driving one log slot to a decision.
#[derive(Debug, Clone)]
pub struct SlotProposer {
  peer_buf: PeerBuf,
  priority_buf: PriorityBuf,
  randomized: bool,
  cfg_epoch: u64,
  old_mask: u64,
  old_vec: Vec<bool>,
  old_quorum: usize,
  new_mask: u64,
  new_vec: Vec<bool>,
  new_quorum: usize,
  role: ProposerRole,
  step: Step,
  own_key: ValueKey,
  working: Proposal,
  reply_mask: ReplyMask,
  reply_count: usize,
  fast_path_ok: bool,
  best_first: Option<Proposal>,
  best_agg: Option<Proposal>,
  decided: bool,
}

impl SlotProposer {
  /// Creates a proposer at round 1, phase 0 for `spec`.
  pub fn new(
    spec: impl Into<QuorumSpec>,
    role: ProposerRole,
    value: Proposal,
    rng: &mut PriorityRng,
  ) -> Self {
    Self::new_with_epoch(spec, 0, role, value, rng)
  }

  /// Creates a proposer tagged with `cfg_epoch` at round 1, phase 0.
  pub fn new_with_epoch(
    spec: impl Into<QuorumSpec>,
    cfg_epoch: u64,
    role: ProposerRole,
    value: Proposal,
    rng: &mut PriorityRng,
  ) -> Self {
    let spec = spec.into();
    let (all_peers, old_quorum, new_quorum, old_mask, old_vec, new_mask, new_vec) = match &spec {
      QuorumSpec::Single(peer_li) => {
        let q = peer_li.len() / 2 + 1;
        let (om, ov) = build_group_mask(peer_li, peer_li);
        (peer_li.clone(), q, 0, om, ov, 0, Vec::new())
      }
      QuorumSpec::Joint { old_li, new_li } => {
        let mut all = union_sorted(old_li, new_li);
        all.sort_unstable();
        let oq = old_li.len() / 2 + 1;
        let nq = new_li.len() / 2 + 1;
        let (om, ov) = build_group_mask(&all, old_li);
        let (nm, nv) = build_group_mask(&all, new_li);
        (all, oq, nq, om, ov, nm, nv)
      }
    };
    let n = all_peers.len();
    let own_key = value.key;
    let working = Proposal {
      priority: LEADER_PRIORITY,
      ..value
    };
    let mut proposer = Self {
      peer_buf: PeerBuf::from_slice(&all_peers),
      priority_buf: PriorityBuf::new(n),
      randomized: false,
      cfg_epoch,
      old_mask,
      old_vec,
      old_quorum,
      new_mask,
      new_vec,
      new_quorum,
      role,
      step: FIRST_STEP,
      own_key,
      working,
      reply_mask: ReplyMask::new(n),
      reply_count: 0,
      fast_path_ok: false,
      best_first: None,
      best_agg: None,
      decided: false,
    };
    proposer.prepare(rng);
    proposer
  }

  /// Returns the voter configuration epoch governing this proposer.
  #[inline]
  pub const fn cfg_epoch(&self) -> u64 {
    self.cfg_epoch
  }

  /// Returns `true` when the working proposal encodes a consensus reconfiguration command.
  #[inline]
  pub(crate) fn is_config_proposal(&self) -> bool {
    crate::config::ConfigCmd::is_config_payload(&self.working.payload)
  }

  #[inline]
  fn quorum_satisfied(&self) -> bool {
    let old_ok = self.reply_mask.count_masked(self.old_mask, &self.old_vec) >= self.old_quorum;
    if !old_ok {
      return false;
    }
    if self.new_quorum == 0 {
      return true;
    }
    self.reply_mask.count_masked(self.new_mask, &self.new_vec) >= self.new_quorum
  }

  /// Returns the proposer's current step.
  #[inline]
  pub const fn step(&self) -> Step {
    self.step
  }

  /// Returns the unique key of the original local proposal driven by this proposer.
  #[inline]
  pub const fn own_key(&self) -> ValueKey {
    self.own_key
  }

  /// Returns the request prepared for recorder `peer` at the current step.
  pub fn request_for(&self, peer: NodeId) -> Option<Proposal> {
    let idx = self.peer_index(peer)?;
    self.proposal_for_idx(idx)
  }

  /// Iterates over unanswered `(peer, proposal)` requests at the current step.
  pub fn pending_req(&self) -> impl Iterator<Item = (NodeId, Proposal)> + '_ {
    self
      .peer_buf
      .as_slice()
      .iter()
      .enumerate()
      .filter(|(i, _)| !self.reply_mask.is_set(*i))
      .filter_map(|(i, &peer)| self.proposal_for_idx(i).map(|prop| (peer, prop)))
  }

  #[inline]
  fn proposal_for_idx(&self, idx: usize) -> Option<Proposal> {
    let priority = if self.randomized {
      self.priority_buf.get(idx)?
    } else {
      self.working.priority
    };
    Some(Proposal {
      priority,
      key: self.working.key,
      payload: self.working.payload.clone(),
    })
  }

  #[inline]
  fn peer_index(&self, peer: NodeId) -> Option<usize> {
    self.peer_buf.as_slice().iter().position(|&p| p == peer)
  }

  fn prepare(&mut self, rng: &mut PriorityRng) {
    let is_leader = self.role == ProposerRole::Leader;
    let randomize = self.step.is_multiple_of(4) && (self.step > FIRST_STEP || !is_leader);
    self.randomized = randomize;
    if randomize {
      let n = self.peer_buf.as_slice().len();
      for p in self.priority_buf.as_mut_slice(n) {
        *p = rng.next_priority();
      }
    }
    self.reply_mask.clear();
    self.reply_count = 0;
    self.fast_path_ok = self.step == FIRST_STEP && is_leader;
    self.best_first = None;
    self.best_agg = None;
  }

  fn advance(&mut self, step: Step, rng: &mut PriorityRng) -> Progress {
    if step > MAX_STEP {
      return Progress::Waiting;
    }
    self.step = step;
    self.prepare(rng);
    Progress::Advanced
  }

  #[inline]
  fn update_best_first(&mut self, cand: Option<Proposal>) {
    if let Some(prop) = cand
      && self.best_first.as_ref().is_none_or(|cur| prop > *cur)
    {
      self.best_first = Some(prop);
    }
  }

  #[inline]
  fn update_best_agg(&mut self, cand: Option<Proposal>) {
    if let Some(prop) = cand
      && self.best_agg.as_ref().is_none_or(|cur| prop > *cur)
    {
      self.best_agg = Some(prop);
    }
  }

  /// Consumes one recorder reply and advances the proposer state machine.
  pub fn on_reply(&mut self, from: NodeId, reply: Reply, rng: &mut PriorityRng) -> Progress {
    let Some(idx) = self.peer_index(from) else {
      return Progress::Waiting;
    };
    if self.decided || reply.req_step != self.step {
      return Progress::Waiting;
    }
    if reply.step > self.step {
      let Some(first) = reply.first else {
        return Progress::Waiting;
      };
      self.working = first;
      return self.advance(reply.step, rng);
    }
    if reply.step < self.step {
      return Progress::Waiting;
    }
    if !self.reply_mask.insert(idx) {
      return Progress::Waiting;
    }
    let phase = self.step % 4;
    if self.step == FIRST_STEP && self.role == ProposerRole::Leader {
      let is_fast = reply
        .first
        .as_ref()
        .is_some_and(|f| f.priority == LEADER_PRIORITY && f.key == self.working.key);
      if !is_fast {
        if self.fast_path_ok && self.reply_count > 0 {
          self.update_best_first(Some(self.working.clone()));
        }
        self.fast_path_ok = false;
        self.update_best_first(reply.first);
      }
    } else if phase == 0 {
      self.update_best_first(reply.first);
    }
    if phase == 2 || phase == 3 {
      self.update_best_agg(reply.prev_agg);
    }
    self.reply_count += 1;
    if !self.quorum_satisfied() {
      return Progress::Waiting;
    }
    match phase {
      0 => {
        if self.step == FIRST_STEP && self.role == ProposerRole::Leader && self.fast_path_ok {
          self.decided = true;
          return Progress::Decided(self.working.clone());
        }
        if let Some(best) = self.best_first.take() {
          self.working = best;
        }
      }
      2 => {
        if self.best_agg.as_ref() == Some(&self.working) {
          self.decided = true;
          return Progress::Decided(self.working.clone());
        }
      }
      3 => {
        if let Some(best) = self.best_agg.take() {
          self.working = best;
        }
      }
      _ => {}
    }
    match self.step.checked_add(1) {
      Some(next) => self.advance(next, rng),
      None => Progress::Waiting,
    }
  }
}
