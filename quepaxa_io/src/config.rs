//! Witness voter configuration, intersecting quorum state, and log-persisted reconfig commands.

use memento_hash::NodeId;

use crate::{
  durable::crc32,
  error::{ConsensusErr, ConsensusResult},
  proposal::Slot,
  replica::MAX_WITNESS_MEMBER,
};

const CFG_MAGIC: [u8; 8] = *b"\0QPXCFG1";
const KIND_JOINT: u8 = 1;
const KIND_FINALIZE: u8 = 2;
const KIND_NOOP: u8 = 3;

// Fixed little-endian CRC32 IEEE checksum matching `durable::crc32(&NOOP_FRAME[..9])`.
const NOOP_FRAME: [u8; CFG_MAGIC.len() + 1 + 4] = [
  0, b'Q', b'P', b'X', b'C', b'F', b'G', b'1', KIND_NOOP, 0xEE, 0x6C, 0x20, 0x37,
];

/// Committed voting phase of the witness group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoterPhase {
  /// Stable single voter set (sorted, deduplicated).
  Single {
    /// Active voting witness members.
    voter_li: Vec<NodeId>,
  },
  /// Intersecting joint consensus (`old_li && new_li`).
  Joint {
    /// Outgoing/existing voter set (sorted, deduplicated).
    old_li: Vec<NodeId>,
    /// Target voter set (sorted, deduplicated).
    new_li: Vec<NodeId>,
  },
}

/// Complete committed voter configuration bound to a log epoch and effective slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoterConfig {
  /// Monotonically increasing configuration epoch (`0` at genesis).
  pub cfg_epoch: u64,
  /// Inclusive log slot where this configuration begins governing voting.
  pub effective_slot: Slot,
  /// Active voting phase.
  pub phase: VoterPhase,
}

impl VoterConfig {
  /// Constructs a genesis single-set configuration at `cfg_epoch = 0, effective_slot = Slot(0)`.
  pub fn genesis(member_li: Vec<NodeId>) -> ConsensusResult<Self> {
    let voter_li = normalize_voter_li(member_li)?;
    Ok(Self {
      cfg_epoch: 0,
      effective_slot: Slot(0),
      phase: VoterPhase::Single { voter_li },
    })
  }

  /// Validates that every voter set in this configuration is non-empty, bounded, and unique.
  pub fn validate(&self) -> ConsensusResult<()> {
    match &self.phase {
      VoterPhase::Single { voter_li } => validate_sorted_unique(voter_li),
      VoterPhase::Joint { old_li, new_li } => {
        validate_sorted_unique(old_li)?;
        validate_sorted_unique(new_li)
      }
    }
  }

  /// Returns `true` when `node` holds a vote in this configuration.
  #[must_use]
  pub fn is_voter(&self, node: NodeId) -> bool {
    match &self.phase {
      VoterPhase::Single { voter_li } => voter_li.binary_search(&node).is_ok(),
      VoterPhase::Joint { old_li, new_li } => {
        old_li.binary_search(&node).is_ok() || new_li.binary_search(&node).is_ok()
      }
    }
  }

  /// Returns `true` when this configuration is in the intersecting `Joint` handoff phase.
  #[must_use]
  pub const fn is_joint(&self) -> bool {
    matches!(self.phase, VoterPhase::Joint { .. })
  }

  /// Returns all sorted unique voters governed by this configuration.
  #[must_use]
  pub fn voter_li(&self) -> Vec<NodeId> {
    match &self.phase {
      VoterPhase::Single { voter_li } => voter_li.clone(),
      VoterPhase::Joint { old_li, new_li } => union_node_li(old_li, new_li),
    }
  }

  /// Returns the minimum intersecting vote count (equal to majority in `Single`).
  #[must_use]
  pub fn quorum(&self) -> usize {
    match &self.phase {
      VoterPhase::Single { voter_li } => voter_li.len() / 2 + 1,
      VoterPhase::Joint { old_li, new_li } => (old_li.len() / 2 + 1).max(new_li.len() / 2 + 1),
    }
  }

  /// Deterministic preferred leader for round-1 fast path in this configuration.
  #[must_use]
  pub fn preferred_leader(&self) -> Option<NodeId> {
    match &self.phase {
      VoterPhase::Single { voter_li } => voter_li.first().copied(),
      VoterPhase::Joint { old_li, new_li } => {
        old_li.first().copied().or_else(|| new_li.first().copied())
      }
    }
  }
}

/// Reconfiguration command replicated inside the consensus log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigCmd {
  /// Transitions from `old_li` to `Joint { old_li, new_li }` starting at `slot + CFG_LAG`.
  Joint {
    /// Target configuration epoch (`cur_epoch + 1`).
    cfg_epoch: u64,
    /// Existing voter set.
    old_li: Vec<NodeId>,
    /// Target voter set.
    new_li: Vec<NodeId>,
  },
  /// Finalizes `Joint` into `Single { new_li }` starting at `slot + CFG_LAG`.
  Finalize {
    /// Target configuration epoch (`cur_epoch + 1`).
    cfg_epoch: u64,
    /// Final voter set.
    new_li: Vec<NodeId>,
  },
}

impl ConfigCmd {
  /// Serializes this reconfiguration command with magic prefix and trailing IEEE CRC32.
  #[must_use]
  pub fn encode(&self) -> Vec<u8> {
    let mut buf = Vec::with_capacity(64);
    buf.extend_from_slice(&CFG_MAGIC);
    match self {
      Self::Joint {
        cfg_epoch,
        old_li,
        new_li,
      } => {
        buf.push(KIND_JOINT);
        buf.extend_from_slice(&cfg_epoch.to_le_bytes());
        write_node_li(&mut buf, old_li);
        write_node_li(&mut buf, new_li);
      }
      Self::Finalize { cfg_epoch, new_li } => {
        buf.push(KIND_FINALIZE);
        buf.extend_from_slice(&cfg_epoch.to_le_bytes());
        write_node_li(&mut buf, new_li);
      }
    }
    let checksum = crc32(&buf);
    buf.extend_from_slice(&checksum.to_le_bytes());
    buf
  }

  /// Attempts to decode and verify a log payload as a [`ConfigCmd`].
  #[must_use]
  pub fn decode(raw: &[u8]) -> Option<Self> {
    let (kind, body) = verify_ctrl_frame(raw)?;
    decode_ctrl_body(kind, body)
  }

  /// Returns `true` when `raw` decodes as a valid CRC32-verified [`ConfigCmd`].
  #[must_use]
  pub fn is_config_payload(raw: &[u8]) -> bool {
    verify_ctrl_frame(raw).is_some_and(|(kind, body)| validate_ctrl_body(kind, body))
  }

  /// Encodes an internal gap-fill noop control frame using the consensus magic and CRC32 checksum.
  #[must_use]
  pub fn encode_noop() -> Vec<u8> {
    NOOP_FRAME.to_vec()
  }

  /// Returns `true` when `raw` is a valid CRC32-verified internal gap-fill noop control frame.
  #[must_use]
  pub fn is_noop_payload(raw: &[u8]) -> bool {
    verify_ctrl_frame(raw).is_some_and(|(kind, body)| kind == KIND_NOOP && body.is_empty())
  }

  /// Returns `true` when `raw` is any valid CRC32-verified internal control frame (`ConfigCmd` or gap-fill noop).
  #[must_use]
  pub fn is_reserved_payload(raw: &[u8]) -> bool {
    let Some((kind, body)) = verify_ctrl_frame(raw) else {
      return false;
    };
    match kind {
      KIND_NOOP => body.is_empty(),
      _ => validate_ctrl_body(kind, body),
    }
  }

  /// Converts this decided command into the [`VoterConfig`] taking effect at `effective_slot`.
  #[must_use]
  pub fn into_voter_config(self, effective_slot: Slot) -> VoterConfig {
    match self {
      Self::Joint {
        cfg_epoch,
        old_li,
        new_li,
      } => VoterConfig {
        cfg_epoch,
        effective_slot,
        phase: VoterPhase::Joint { old_li, new_li },
      },
      Self::Finalize { cfg_epoch, new_li } => VoterConfig {
        cfg_epoch,
        effective_slot,
        phase: VoterPhase::Single { voter_li: new_li },
      },
    }
  }
}

fn verify_ctrl_frame(raw: &[u8]) -> Option<(u8, &[u8])> {
  if raw.len() < CFG_MAGIC.len() + 1 + 4 || raw[..CFG_MAGIC.len()] != CFG_MAGIC {
    return None;
  }
  let body_end = raw.len() - 4;
  let want_crc = u32::from_le_bytes([
    raw[body_end],
    raw[body_end + 1],
    raw[body_end + 2],
    raw[body_end + 3],
  ]);
  if crc32(&raw[..body_end]) != want_crc {
    return None;
  }
  Some((raw[CFG_MAGIC.len()], &raw[CFG_MAGIC.len() + 1..body_end]))
}

fn validate_ctrl_body(kind: u8, cur: &[u8]) -> bool {
  if cur.len() < 8 {
    return false;
  }
  let rest = &cur[8..];
  match kind {
    KIND_JOINT => validate_raw_node_li(rest)
      .and_then(validate_raw_node_li)
      .is_some_and(|tail| tail.is_empty()),
    KIND_FINALIZE => validate_raw_node_li(rest).is_some_and(|tail| tail.is_empty()),
    _ => false,
  }
}

fn validate_raw_node_li(mut cur: &[u8]) -> Option<&[u8]> {
  if cur.len() < 2 {
    return None;
  }
  let cnt = usize::from(u16::from_le_bytes([cur[0], cur[1]]));
  cur = &cur[2..];
  if cnt == 0 || cnt > MAX_WITNESS_MEMBER || cur.len() < cnt * 8 {
    return None;
  }
  let mut prev: Option<NodeId> = None;
  for _ in 0..cnt {
    let id = NodeId(u64::from_le_bytes([
      cur[0], cur[1], cur[2], cur[3], cur[4], cur[5], cur[6], cur[7],
    ]));
    if let Some(prev_id) = prev
      && prev_id >= id
    {
      return None;
    }
    prev = Some(id);
    cur = &cur[8..];
  }
  Some(cur)
}

fn decode_ctrl_body(kind: u8, mut cur: &[u8]) -> Option<ConfigCmd> {
  if cur.len() < 8 {
    return None;
  }
  let cfg_epoch = u64::from_le_bytes([
    cur[0], cur[1], cur[2], cur[3], cur[4], cur[5], cur[6], cur[7],
  ]);
  cur = &cur[8..];
  match kind {
    KIND_JOINT => {
      let (old_li, rest) = read_node_li(cur)?;
      let (new_li, rest) = read_node_li(rest)?;
      if !rest.is_empty() {
        return None;
      }
      validate_sorted_unique(&old_li).ok()?;
      validate_sorted_unique(&new_li).ok()?;
      Some(ConfigCmd::Joint {
        cfg_epoch,
        old_li,
        new_li,
      })
    }
    KIND_FINALIZE => {
      let (new_li, rest) = read_node_li(cur)?;
      if !rest.is_empty() {
        return None;
      }
      validate_sorted_unique(&new_li).ok()?;
      Some(ConfigCmd::Finalize { cfg_epoch, new_li })
    }
    _ => None,
  }
}

pub(crate) fn normalize_voter_li(mut raw: Vec<NodeId>) -> ConsensusResult<Vec<NodeId>> {
  if raw.is_empty() || raw.len() > MAX_WITNESS_MEMBER {
    return Err(ConsensusErr::InvalidMemberSet);
  }
  raw.sort_unstable();
  validate_sorted_unique(&raw)?;
  Ok(raw)
}

fn validate_sorted_unique(li: &[NodeId]) -> ConsensusResult<()> {
  if li.is_empty() || li.len() > MAX_WITNESS_MEMBER {
    return Err(ConsensusErr::InvalidMemberSet);
  }
  for pair in li.windows(2) {
    if pair[0] >= pair[1] {
      return Err(ConsensusErr::InvalidMemberSet);
    }
  }
  Ok(())
}

pub(crate) fn union_node_li(a: &[NodeId], b: &[NodeId]) -> Vec<NodeId> {
  let mut out = Vec::with_capacity(a.len() + b.len());
  out.extend_from_slice(a);
  out.extend_from_slice(b);
  out.sort_unstable();
  out.dedup();
  out
}

fn write_node_li(buf: &mut Vec<u8>, li: &[NodeId]) {
  let len = li.len() as u16;
  buf.extend_from_slice(&len.to_le_bytes());
  for &id in li {
    buf.extend_from_slice(&id.0.to_le_bytes());
  }
}

fn read_node_li(mut cur: &[u8]) -> Option<(Vec<NodeId>, &[u8])> {
  if cur.len() < 2 {
    return None;
  }
  let cnt = usize::from(u16::from_le_bytes([cur[0], cur[1]]));
  cur = &cur[2..];
  if cnt == 0 || cnt > MAX_WITNESS_MEMBER || cur.len() < cnt * 8 {
    return None;
  }
  let mut out = Vec::with_capacity(cnt);
  for _ in 0..cnt {
    let id = u64::from_le_bytes([
      cur[0], cur[1], cur[2], cur[3], cur[4], cur[5], cur[6], cur[7],
    ]);
    out.push(NodeId(id));
    cur = &cur[8..];
  }
  Some((out, cur))
}
