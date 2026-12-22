# memento_hash

Anell de ruteig de nodes i hash consistent MementoHash que admeten migracions mínimes i la recuperació de ranures segons l'ordre d'últim entrat, primer sortit.

Basat en JumpHash, s'hi amplia una taula lleugera de registres de substitució; quan qualsevol node entra o surt, només migren les dades de les ranures afectades, sense necessitat d'un anell de nodes virtuals ni d'un gran consum de memòria. El tipus d'identificador admet de manera nativa la codificació i descodificació binària `icode`, sense dependre de `serde`.

## Exemple d'ús

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Utilitza directament JumpHash per mapejar a 64 galledes.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash admet l'eliminació de qualsevol galleda i la recuperació segons l'ordre d'últim entrat, primer sortit.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing mapeja claus i particions a qualsevol NodeId.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId i ShardId utilitzen la codificació i descodificació icode, sense dependència de serde.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Descripció de les interfícies

- `hash64`: funció de hash determinista de 64 bits amb llavor i multiplataforma.
- `jump_hash` i `bucket_in`: funcions sense estat de distribució en galledes JumpHash.
- `MementoHash`: motor de hash que admet l'addició i l'eliminació de qualsevol ranura i manté la monotonicitat i les migracions mínimes.
- `NodeRing`: anell de ruteig distribuït per a qualsevol `NodeId` i `ShardId`.
- `NodeId` i `ShardId`: tipus d'identificadors de node i de partició que implementen `icode::Encode` i `icode::Decode`.
- `Error` i `Result`: cobreixen estats d'error com ara anell buit, nombre de galledes no vàlid, nodes duplicats i desbordament d'índex.

## Dependències

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
