# memento_hash

Konsistent hashning med MementoHash och nodrutningsring som stöder minimal migration och LIFO-återställning av platser.

Bygger på JumpHash med en lättviktig tabell för ersättningsposter. När valfri nod läggs till eller tas bort migreras endast data för de berörda platserna, utan behov av virtuell nodring eller stor minnesanvändning. Identifieringstyperna har inbyggt stöd för binär kodning/avkodning med `icode` och inget beroende av `serde`.

## Användningsexempel

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Använd JumpHash direkt för att mappa till 64 hinkar.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash stöder borttagning av valfria hinkar och LIFO-återställning.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing mappar nycklar och shardar till valfria NodeId.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId och ShardId kodas/avkodas med icode, utan beroende av serde.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Gränssnittsbeskrivning

- `hash64`: Plattformsoberoende deterministisk 64-bitars hashfunktion med seed.
- `jump_hash` och `bucket_in`: Tillståndslösa funktioner för JumpHash-hinkning.
- `MementoHash`: En hashmotor som stöder tillägg och borttagning av valfria platser samtidigt som monotonicitet och minimal migration bibehålls.
- `NodeRing`: En distribuerad rutningsring för valfria `NodeId` och `ShardId`.
- `NodeId` och `ShardId`: Identifieringstyper för noder och shardar som implementerar `icode::Encode` och `icode::Decode`.
- `Error` och `Result`: Täcker felstatusar som tom ring, ogiltigt antal hinkar, duplicerade noder och indexöverskridning.

## Beroenden

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
