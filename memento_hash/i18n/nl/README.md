# memento_hash

MementoHash-consistente hashing en een node-routingring die minimale migratie en 'last-in, first-out'-slotherstel ondersteunen.

Op basis van JumpHash wordt een lichtgewicht vervangingsregistratietafel ontwikkeld; wanneer een node online of offline gaat, worden uitsluitend de gegevens van de getroffen slots gemigreerd, zonder de noodzaak van een ring met virtuele nodes of een groot geheugengebruik. Het identificatietype ondersteunt native binaire codering/decodering van `icode` en is niet afhankelijk van `serde`.

## Gebruiksvoorbeeld

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Gebruik JumpHash rechtstreeks om te mappen naar 64 buckets.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash ondersteunt het verwijderen van willekeurige buckets en 'last-in, first-out'-herstel.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing mapt sleutels en shards naar een willekeurige NodeId.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId en ShardId gebruiken icode-codering/decodering, zonder serde-afhankelijkheid.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Interfacebeschrijving

- `hash64`: een platformonafhankelijke, deterministische 64-bits hashfunctie met seed.
- `jump_hash` en `bucket_in`: stateless JumpHash-functies voor bucketindeling.
- `MementoHash`: een hash-engine die het toevoegen en verwijderen van willekeurige slots ondersteunt terwijl monotoniciteit en minimale migratie behouden blijven.
- `NodeRing`: een gedistribueerde routingring voor willekeurige `NodeId` en `ShardId`.
- `NodeId` en `ShardId`: identificatietypes voor nodes en shards die `icode::Encode` en `icode::Decode` implementeren.
- `Error` en `Result`: dekken foutstatussen zoals een lege ring, een ongeldig aantal buckets, dubbele nodes en indexoverflow.

## Afhankelijkheden

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
