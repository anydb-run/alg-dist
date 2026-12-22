# memento_hash

Konsistent hashing med MementoHash og node-routingkreds, der understøtter minimal migration og LIFO-genopretning af slots.

En letvægts erstatningstabel baseret på JumpHash. Når en node tilføjes eller fjernes, migreres data kun i de berørte slots, uden behov for en virtuel nodekreds eller stort hukommelsesforbrug. Identifikationstyperne understøtter indbygget binær `icode`-kodning/afkodning uden afhængighed af `serde`.

## Brugseksempel

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Brug JumpHash direkte til at kortlægge til 64 buckets.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash understøtter fjernelse af vilkårlige buckets og LIFO-genopretning.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing kortlægger nøgler og shards til vilkårlige NodeId'er.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId og ShardId bruger icode-kodning/afkodning uden serde-afhængighed.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Grænsefladespecifikation

- `hash64`: Deterministisk 64-bit hashfunktion med seed, der fungerer på tværs af platforme.
- `jump_hash` og `bucket_in`: Tilstandsløse JumpHash-funktioner til bucket-inddeling.
- `MementoHash`: Hashmotor, der understøtter tilføjelse og fjernelse af vilkårlige slots, mens monotonicitet og minimal migration bevares.
- `NodeRing`: Distribueret routingkreds målrettet vilkårlige `NodeId` og `ShardId`.
- `NodeId` og `ShardId`: Identifikationstyper for noder og shards, der implementerer `icode::Encode` og `icode::Decode`.
- `Error` og `Result`: Dækker fejltilstande som tom kreds, ugyldigt antal buckets, duplikerede noder og indeksoverflow.

## Afhængigheder

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
