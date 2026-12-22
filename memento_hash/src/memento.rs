//! Deterministic MementoHash consistent hashing engine.
//!
//! Starts from Jump consistent hashing over the b-array and tracks removed
//! buckets via a minimal replacement table supporting LIFO restoration.

use icode::{Decode, Encode};
use ihash::{HashMap, HashMapExt, HashSet, HashSetExt};

use crate::error::{Error, Result};

const SPLITMIX_GAMMA: u64 = 0x9E37_79B9_7F4A_7C15;
const JUMP_MULT: u64 = 2_862_933_555_777_941_757;
const FLAT_REPLACER_LIMIT: u32 = 8192;

#[derive(Debug, Clone, Copy)]
struct Entry {
  replacer: u32,
  prev_removed: u32,
}

/// Avalanche finalizer producing well-distributed 64-bit hashes.
#[inline]
fn fmix64(mut x: u64) -> u64 {
  x ^= x >> 30;
  x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
  x ^= x >> 27;
  x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
  x ^ (x >> 31)
}

/// Deterministic seeded 64-bit mix for an integer key.
#[inline]
fn mix_u64(key: u64, seed: u64) -> u64 {
  fmix64(key.wrapping_add(seed.wrapping_mul(SPLITMIX_GAMMA)))
}

/// Deterministic cross-platform seeded 64-bit hash over arbitrary bytes.
#[inline]
pub fn hash64(key: &[u8], seed: u64) -> u64 {
  let mut h = seed.wrapping_add((key.len() as u64).wrapping_mul(SPLITMIX_GAMMA));
  let (chunks, tail) = key.as_chunks::<8>();
  for chunk in chunks {
    let word = u64::from_le_bytes(*chunk);
    h = fmix64(h ^ word.wrapping_mul(SPLITMIX_GAMMA));
  }
  if !tail.is_empty() {
    let mut last = [0u8; 8];
    last[..tail.len()].copy_from_slice(tail);
    let word = u64::from_le_bytes(last);
    h = fmix64(h ^ word.wrapping_mul(0x94D0_49BB_1331_11EB));
  }
  fmix64(h)
}

/// Jump consistent hash mapping `key` into `[0, n_bin)`.
///
/// Precondition: `n_bin >= 1`.
#[inline]
fn jump_hash_unchecked(mut key: u64, n_bin: u32) -> u32 {
  if n_bin <= 1 {
    return 0;
  }
  let n = u64::from(n_bin);
  let mut b = 0u64;
  let mut j = 0u64;
  while j < n {
    b = j;
    key = key.wrapping_mul(JUMP_MULT).wrapping_add(1);
    let denom = (key >> 33) + 1;
    j = ((b + 1) << 31) / denom;
  }
  b as u32
}

/// Jump consistent hash mapping a 64-bit key into `[0, n_bin)`.
#[inline]
pub fn jump_hash(key: u64, n_bin: u32) -> Result<u32> {
  if n_bin == 0 {
    return Err(Error::InvalidBinCount);
  }
  Ok(jump_hash_unchecked(key, n_bin))
}

/// Maps arbitrary byte `key` into `[0, n_bin)` using deterministic hashing and JumpHash.
#[inline]
pub fn bucket_in(key: &[u8], n_bin: u32) -> Result<u32> {
  jump_hash(hash64(key, 0), n_bin)
}

/// Exported replacement-chain entry for a single removed bucket.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Encode, Decode)]
pub struct MementoEntry {
  /// Removed bucket index.
  pub bucket: u32,
  /// Active bucket count right before this removal.
  pub replacer: u32,
  /// Previously removed bucket index, or `b_array_size` sentinel.
  pub prev_removed: u32,
}

/// Complete serializable snapshot of a [`MementoHash`] engine state.
#[derive(Debug, Clone, PartialEq, Eq, Encode, Decode)]
pub struct MementoSnapshot {
  /// Capacity of the b-array including removed buckets.
  pub b_array_size: u32,
  /// Head of the LIFO removal chain, or `b_array_size` when empty.
  pub last_removed: u32,
  /// Removed entries ordered from `last_removed` back to the sentinel.
  pub removed_li: Vec<MementoEntry>,
}

/// MementoHash engine supporting minimal-disruption bucket add and remove.
#[derive(Debug, Clone)]
pub struct MementoHash {
  b_array_size: u32,
  last_removed: u32,
  memento: HashMap<u32, Entry>,
  // Dense replacer cache for b_array_size <= FLAT_REPLACER_LIMIT; 0 encodes active.
  flat_replacer: Vec<u32>,
}

impl MementoHash {
  /// Creates a new MementoHash engine with `init_size` active buckets `[0, init_size)`.
  pub fn new(init_size: u32) -> Result<Self> {
    if init_size == 0 {
      return Err(Error::EmptyRing);
    }
    Ok(Self {
      b_array_size: init_size,
      last_removed: init_size,
      memento: HashMap::new(),
      flat_replacer: Vec::new(),
    })
  }

  /// Returns the number of currently active buckets.
  #[inline]
  pub fn active_len(&self) -> u32 {
    self.b_array_size - (self.memento.len() as u32)
  }

  /// Returns the current b-array capacity including removed slots.
  #[inline]
  pub const fn capacity_len(&self) -> u32 {
    self.b_array_size
  }

  /// Returns whether `bucket` is currently active.
  #[inline]
  pub fn is_active(&self, bucket: u32) -> bool {
    if bucket >= self.b_array_size {
      return false;
    }
    if self.memento.is_empty() {
      return true;
    }
    if (bucket as usize) < self.flat_replacer.len() {
      return self.flat_replacer[bucket as usize] == 0;
    }
    !self.memento.contains_key(&bucket)
  }

  /// Restores the most recently removed bucket or expands the b-array by one.
  pub fn add_bucket(&mut self) -> Result<u32> {
    let bucket = self.last_removed;
    let next_size = bucket.checked_add(1).ok_or(Error::BucketOverflow)?;
    if self.memento.is_empty() {
      self.last_removed = next_size;
      self.b_array_size = self.b_array_size.max(next_size);
      return Ok(bucket);
    }
    if let Some(entry) = self.memento.remove(&bucket) {
      self.last_removed = entry.prev_removed;
      if let Some(cell) = self.flat_replacer.get_mut(bucket as usize) {
        *cell = 0;
      }
      if self.memento.is_empty() {
        self.flat_replacer.clear();
      }
    } else {
      self.last_removed = next_size;
    }
    self.b_array_size = self.b_array_size.max(next_size);
    if self.b_array_size > FLAT_REPLACER_LIMIT {
      self.flat_replacer.clear();
    } else if !self.flat_replacer.is_empty()
      && self.flat_replacer.len() < self.b_array_size as usize
    {
      self.flat_replacer.resize(self.b_array_size as usize, 0);
    }
    Ok(bucket)
  }

  /// Removes `bucket` from the active set, keeping at least one active bucket.
  pub fn remove_bucket(&mut self, bucket: u32) -> Result<()> {
    if !self.is_active(bucket) {
      return Err(Error::BucketNotFound(bucket));
    }
    let active = self.active_len();
    if active <= 1 {
      return Err(Error::CannotRemoveLastBucket);
    }
    // Fast-path tail shrink when no interior buckets are remembered.
    if self.last_removed == self.b_array_size && bucket == self.b_array_size - 1 {
      self.b_array_size = bucket;
      self.last_removed = bucket;
      if !self.flat_replacer.is_empty() {
        self.flat_replacer.truncate(bucket as usize);
      }
      return Ok(());
    }
    let replacer = active - 1;
    self.memento.insert(
      bucket,
      Entry {
        replacer,
        prev_removed: self.last_removed,
      },
    );
    self.last_removed = bucket;
    if self.b_array_size <= FLAT_REPLACER_LIMIT {
      if self.flat_replacer.is_empty() {
        self.flat_replacer.resize(self.b_array_size as usize, 0);
        for (&b, entry) in &self.memento {
          self.flat_replacer[b as usize] = entry.replacer;
        }
      } else {
        if self.flat_replacer.len() < self.b_array_size as usize {
          self.flat_replacer.resize(self.b_array_size as usize, 0);
        }
        self.flat_replacer[bucket as usize] = replacer;
      }
    }
    Ok(())
  }

  #[inline]
  fn replacer_flat(&self, bucket: u32) -> Option<u32> {
    debug_assert!((bucket as usize) < self.flat_replacer.len());
    // SAFETY: `flat_replacer.len() == b_array_size` whenever non-empty,
    // and every probe stays strictly below `b_array_size`.
    let r = unsafe { *self.flat_replacer.get_unchecked(bucket as usize) };
    if r == 0 { None } else { Some(r) }
  }

  #[inline]
  fn replacer_map(&self, bucket: u32) -> Option<u32> {
    self.memento.get(&bucket).map(|entry| entry.replacer)
  }

  /// Resolves a 64-bit key to an active bucket index.
  #[inline]
  pub fn bucket_u64(&self, key_u64: u64) -> u32 {
    let mut b = jump_hash_unchecked(key_u64, self.b_array_size);
    if self.memento.is_empty() {
      return b;
    }
    if !self.flat_replacer.is_empty() {
      while let Some(replacer) = self.replacer_flat(b) {
        let h = mix_u64(key_u64, u64::from(b).wrapping_add(1));
        b = (h % u64::from(replacer)) as u32;
        while let Some(next_r) = self.replacer_flat(b) {
          if next_r < replacer {
            break;
          }
          b = next_r;
        }
      }
      return b;
    }
    while let Some(replacer) = self.replacer_map(b) {
      let h = mix_u64(key_u64, u64::from(b).wrapping_add(1));
      b = (h % u64::from(replacer)) as u32;
      while let Some(next_r) = self.replacer_map(b) {
        if next_r < replacer {
          break;
        }
        b = next_r;
      }
    }
    b
  }

  /// Exports the exact b-array size, LIFO removal head, and replacement chain.
  pub fn snapshot(&self) -> MementoSnapshot {
    let mut removed_li = Vec::with_capacity(self.memento.len());
    let mut cur = self.last_removed;
    while cur != self.b_array_size {
      let Some(entry) = self.memento.get(&cur) else {
        break;
      };
      removed_li.push(MementoEntry {
        bucket: cur,
        replacer: entry.replacer,
        prev_removed: entry.prev_removed,
      });
      cur = entry.prev_removed;
    }
    MementoSnapshot {
      b_array_size: self.b_array_size,
      last_removed: self.last_removed,
      removed_li,
    }
  }

  /// Validates and restores a [`MementoHash`] engine from an exported [`MementoSnapshot`].
  pub fn from_snapshot(snap: &MementoSnapshot) -> Result<Self> {
    if snap.b_array_size == 0 || snap.removed_li.len() >= snap.b_array_size as usize {
      return Err(Error::EmptyRing);
    }
    if snap.removed_li.is_empty() {
      if snap.last_removed != snap.b_array_size {
        return Err(Error::InvalidReplacementChain(snap.last_removed));
      }
      return Ok(Self {
        b_array_size: snap.b_array_size,
        last_removed: snap.last_removed,
        memento: HashMap::new(),
        flat_replacer: Vec::new(),
      });
    }

    let mut memento = HashMap::with_capacity(snap.removed_li.len());
    for entry in &snap.removed_li {
      if entry.bucket >= snap.b_array_size
        || entry.replacer == 0
        || entry.replacer >= snap.b_array_size
      {
        return Err(Error::InvalidReplacementChain(entry.bucket));
      }
      if memento
        .insert(
          entry.bucket,
          Entry {
            replacer: entry.replacer,
            prev_removed: entry.prev_removed,
          },
        )
        .is_some()
      {
        return Err(Error::InvalidReplacementChain(entry.bucket));
      }
    }

    let active_now = snap.b_array_size - (snap.removed_li.len() as u32);
    let mut visited = HashSet::with_capacity(snap.removed_li.len());
    let mut cur = snap.last_removed;
    for k in 0..snap.removed_li.len() {
      let Some(entry) = memento.get(&cur) else {
        return Err(Error::InvalidReplacementChain(cur));
      };
      if !visited.insert(cur) {
        return Err(Error::InvalidReplacementChain(cur));
      }
      let expected_replacer = active_now + (k as u32);
      if entry.replacer != expected_replacer {
        return Err(Error::InvalidReplacementChain(cur));
      }
      cur = entry.prev_removed;
    }
    if cur != snap.b_array_size {
      return Err(Error::InvalidReplacementChain(cur));
    }

    let mut flat_replacer = Vec::new();
    if snap.b_array_size <= FLAT_REPLACER_LIMIT {
      flat_replacer.resize(snap.b_array_size as usize, 0);
      for (&b, entry) in &memento {
        flat_replacer[b as usize] = entry.replacer;
      }
    }

    Ok(Self {
      b_array_size: snap.b_array_size,
      last_removed: snap.last_removed,
      memento,
      flat_replacer,
    })
  }

  /// Resolves an arbitrary byte key to an active bucket index.
  #[inline]
  pub fn bucket(&self, key: &[u8]) -> u32 {
    self.bucket_u64(hash64(key, 0))
  }
}
