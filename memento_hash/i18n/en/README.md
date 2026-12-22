# memento_hash

MementoHash consistent hashing and node routing ring with minimal migration and LIFO slot recovery.

Extends JumpHash with a lightweight replacement record table so that when any node goes online or offline, only data in the affected slots is migrated—no virtual node ring or large memory footprint required. The identifier types natively support `icode` binary encoding/decoding with no `serde` dependency.

## Usage example

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Directly map to 64 buckets using JumpHash.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash supports removing any bucket and recovering it in LIFO order.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing maps keys and shards to any NodeId.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId and ShardId use icode for encoding/decoding, with no serde dependency.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Interface overview

- `hash64`: A cross-platform deterministic 64-bit seeded hash function.
- `jump_hash` and `bucket_in`: Stateless JumpHash bucketing functions.
- `MementoHash`: A hashing engine that supports adding or removing any slot while preserving monotonicity and minimizing migration.
- `NodeRing`: A distributed routing ring for arbitrary `NodeId` and `ShardId` values.
- `NodeId` and `ShardId`: Node and shard identifier types implementing `icode::Encode` and `icode::Decode`.
- `Error` and `Result`: Error states covering an empty ring, invalid bucket count, duplicate nodes, and index overflow.

## Dependencies

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
