# memento_hash

MementoHash-konsistenthashing og en ruteringsring for noder med støtte for minimal migrering og LIFO-gjenoppretting av slot.

Basert på JumpHash utvides det med en lettvekts erstatningsregistreringstabell; når en node kobles til eller fra, migreres bare data i berørte slot, uten behov for en virtuell nodering eller stort minneforbruk. Identifikatortypene støtter nativt binær koding/dekoding med `icode`, uten avhengighet av `serde`.

## Brukseksempel

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Bruk JumpHash direkte til å mappe til 64 bøtter.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash støtter fjerning av vilkårlige bøtter og LIFO-gjenoppretting.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing mapper nøkler og shards til vilkårlige NodeId-er.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId og ShardId bruker icode til koding/dekoding, uten serde-avhengighet.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Grensesnittbeskrivelse

- `hash64`: Plattformuavhengig deterministisk 64-bits hashfunksjon med frø.
- `jump_hash` og `bucket_in`: Tilstandsløse JumpHash-funksjoner for bøtteinndeling.
- `MementoHash`: Hashmotor som støtter tilføying og fjerning av vilkårlige slot, og som opprettholder monotonicitet og minimal migrering.
- `NodeRing`: Distribuert ruteringsring for vilkårlige `NodeId`-er og `ShardId`-er.
- `NodeId` og `ShardId`: Node- og shard-identifikatortyper som implementerer `icode::Encode` og `icode::Decode`.
- `Error` og `Result`: Dekker feiltilstander som tom ring, ugyldig antall bøtter, dupliserte noder og indeksoverløp.

## Avhengigheter

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
