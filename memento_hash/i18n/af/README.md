# memento_hash

MementoHash-konsekwente hashing en noduroeteringsring wat minimale migrasie en laaste-in, eerste-uit-terugstelling van slotte ondersteun.

Op basis van JumpHash uitgebrei na ’n ligte vervangingsrekordtabel; wanneer enige nodus aanlyn of aflyn gaan, word slegs die data in die beïnvloede slotte gemigreer, sonder die behoefte aan ’n virtuele-nodusring of groot geheuegebruik. Die identifikasietipe ondersteun inheems binêre kodeer- en ontkodering met `icode` en hang nie van `serde` af nie.

## Gebruiksvoorbeeld

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Gebruik JumpHash direk om na 64 tenks te mapeer.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash ondersteun die verwydering van enige tenk en laaste-in, eerste-uit-terugstelling.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing mapeer sleutels en skyfies na enige NodeId.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId en ShardId gebruik icode-kodeer- en ontkodering, sonder afhangigheid van serde.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Koppelvlakverduideliking

- `hash64`: ’n platformoorskrydende deterministiese 64-bis-hashfunksie met ’n saad.
- `jump_hash` en `bucket_in`: toestandlose JumpHash-tenkfunksies.
- `MementoHash`: ’n hash-enjin wat die toevoeging en verwydering van enige slot ondersteun, terwyl monotonisiteit en minimale migrasie behoue bly.
- `NodeRing`: ’n verspreide roeteringsring vir enige `NodeId` en `ShardId`.
- `NodeId` en `ShardId`: nodus- en skyfie-identifikasietipes wat `icode::Encode` en `icode::Decode` implementeer.
- `Error` en `Result`: dek fouttoestande soos ’n leë ring, ongeldige aantal tenks, herhalende nodusse en indeksoorloop.

## Afhangighede

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
