# memento_hash

Konsistenshashing og node-ruteringsring (MementoHash) med minimal migrering og gjenoppretting av slotar i LIFO-rekkefølgje.

Utvid JumpHash med ei lettvekts erstatningsliste; når valfrie nodar blir lagde til eller tekkne ut, migrerast berre dataa i dei påverka slotane, utan behov for ein ring med virtuelle nodar eller stort minnebruk. Identitetstypen støttar opphavleg binær koding og dekoding av `icode` og er ikkje avhengig av `serde`.

## Bruksempel

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Bruk JumpHash direkte til å mappe til 64 bøtter.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash støttar fjerning av valfrie bøtter og gjenoppretting i LIFO-rekkefølgje.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing mapper nøklar og shardar til valfrie NodeId-ar.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId og ShardId blir koda og dekoda med icode, utan avhengnad av serde.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Grensesnittskildring

- `hash64`: ein plattformuavhengig deterministisk 64-bits hashfunksjon med frø.
- `jump_hash` og `bucket_in`: tilstandsfridde JumpHash-funksjonar for inndeling i bøtter.
- `MementoHash`: ein hashmotor som støttar legging til og fjerning av valfrie slotar, med bevart monotoniet og minimal migrering.
- `NodeRing`: ein distribuert ruteringsring for valfrie `NodeId`-ar og `ShardId`-ar.
- `NodeId` og `ShardId`: identitetstypar for nodar og shardar som implementerer `icode::Encode` og `icode::Decode`.
- `Error` og `Result`: dekkjer feiltilstandar som tom ring, ugyldig talet på bøtter, dupliserte nodar og indeksflyt.

## Avhengnader

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
