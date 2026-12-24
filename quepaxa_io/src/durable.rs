//! Durable persistence records, write-ahead tokens, and CRC32-verified snapshots.

use memento_hash::NodeId;

use crate::{
  config::VoterConfig,
  proposal::{Proposal, Slot},
  register::Register,
};

const CRC32_POLY: u32 = 0xEDB8_8320;

const CRC32_TABLE: [u32; 256] = {
  let mut table = [0u32; 256];
  let mut i = 0usize;
  while i < 256 {
    let mut c = i as u32;
    let mut j = 0usize;
    while j < 8 {
      if (c & 1) != 0 {
        c = CRC32_POLY ^ (c >> 1);
      } else {
        c >>= 1;
      }
      j += 1;
    }
    table[i] = c;
    i += 1;
  }
  table
};

/// Computes the standard IEEE CRC32 checksum of `data`.
#[must_use]
pub fn crc32(data: &[u8]) -> u32 {
  let mut crc = !0u32;
  for &byte in data {
    let idx = ((crc ^ u32::from(byte)) & 0xFF) as usize;
    crc = CRC32_TABLE[idx] ^ (crc >> 8);
  }
  !crc
}

/// Compacted application snapshot marker with IEEE CRC32 integrity checksum.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
  /// Highest log slot covered by this snapshot (inclusive).
  pub through_slot: Slot,
  /// Opaque serialized state machine bytes.
  pub state_byte: Vec<u8>,
  /// IEEE CRC32 checksum computed over `state_byte`.
  pub crc32: u32,
  /// Committed voter configuration governing slots after `through_slot`, when recorded.
  pub voter_cfg: Option<VoterConfig>,
}

impl Snapshot {
  /// Constructs a checksummed snapshot covering `through_slot`.
  #[must_use]
  pub fn new(through_slot: Slot, state_byte: Vec<u8>) -> Self {
    let checksum = crc32(&state_byte);
    Self {
      through_slot,
      state_byte,
      crc32: checksum,
      voter_cfg: None,
    }
  }

  /// Constructs a checksummed snapshot paired with the committed voter configuration at `through_slot + 1`.
  #[must_use]
  pub fn new_with_cfg(through_slot: Slot, state_byte: Vec<u8>, voter_cfg: VoterConfig) -> Self {
    let checksum = crc32(&state_byte);
    Self {
      through_slot,
      state_byte,
      crc32: checksum,
      voter_cfg: Some(voter_cfg),
    }
  }

  /// Verifies that `crc32` matches `state_byte` and any embedded voter configuration is valid.
  #[must_use]
  #[inline]
  pub fn verify(&self) -> bool {
    crc32(&self.state_byte) == self.crc32
      && self
        .voter_cfg
        .as_ref()
        .is_none_or(|vc| vc.validate().is_ok())
  }
}

/// Token correlating an [`crate::Action::Persist`] with its [`crate::Input::Persisted`] ack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PersistId(pub u64);

/// How an [`crate::Action::Persist`] batch updates durable storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PersistMode {
  /// Append `records` after all previously persisted records.
  Append,
  /// Atomically replace all previously persisted records with `records`.
  Replace,
}

impl PersistMode {
  /// Returns `true` when this persist atomically replaces prior durable state.
  #[must_use]
  #[inline]
  pub const fn is_replace(self) -> bool {
    matches!(self, Self::Replace)
  }
}

/// Durable record emitted by [`crate::Replica`] and replayed by [`crate::Replica::recover`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PersistRecord {
  /// Full recorder register state for `slot` after a durable mutation.
  Register {
    /// Target log slot.
    slot: Slot,
    /// Recorder register snapshot.
    register: Register,
  },
  /// Agreed proposal recorded for `slot`.
  Decided {
    /// Decided log slot.
    slot: Slot,
    /// Decided proposal value.
    proposal: Proposal,
  },
  /// Highest contiguous commit frontier (`next_commit_slot`).
  CommitFrontier {
    /// Next slot yet to be committed contiguously.
    next_commit_slot: u64,
  },
  /// Monotonic local proposal sequence allocator watermark.
  Seq {
    /// Next sequence number to allocate for local proposals.
    next_seq: u64,
  },
  /// Checksummed compacted snapshot covering `through_slot`.
  Snapshot(Snapshot),
  /// Checkpoint header capturing witness membership, logical clock, and watermarks.
  Meta {
    /// Genesis sorted witness group member list.
    member_li: Vec<NodeId>,
    /// Logical tick clock at checkpoint time.
    tick_now: u64,
    /// Next local proposal sequence number.
    next_seq: u64,
    /// Next contiguous commit slot.
    next_commit_slot: u64,
    /// Highest compacted snapshot slot, if any.
    snap_through: Option<Slot>,
    /// Committed voter configuration at checkpoint time, if reconfigured or explicit.
    voter_cfg: Option<VoterConfig>,
  },
}
