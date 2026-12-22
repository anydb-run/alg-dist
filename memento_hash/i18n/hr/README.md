# memento_hash

MementoHash konzistentno hasiranje i čvorovni usmjerivački prsten s minimalnom migracijom i obnovom utora po načelu „zadnji ušao, prvi izašao“.

Na temelju JumpHasha proširena je lagana tablica zapisa zamjene: pri dodavanju ili uklanjanju bilo kojeg čvora migriraju se samo podaci iz pogođenih utora, bez potrebe za prstenom virtualnih čvorova i velikim memorijskim opterećenjem. Tip oznake izvorno podržava binarno kodiranje i dekodiranje `icode` bez ovisnosti o `serde`.

## Primjer uporabe

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Izravno preslikavanje na 64 kante pomoću JumpHasha.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash podržava uklanjanje bilo koje kante i obnovu po načelu „zadnji ušao, prvi izašao“.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing preslikava ključeve i particije na bilo koji NodeId.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId i ShardId kodiraju se i dekodiraju pomoću icodea, bez ovisnosti o serde.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Opis sučelja

- `hash64`: deterministička 64-bitna hasirna funkcija s početnom vrijednošću, platformski neovisna.
- `jump_hash` i `bucket_in`: funkcije za raspoređivanje u kante bez stanja na temelju JumpHasha.
- `MementoHash`: hasirni mehanizam koji podržava dodavanje i uklanjanje bilo kojeg utora, uz očuvanje monotonosti i minimalnu migraciju.
- `NodeRing`: distribuirani usmjerivački prsten prilagođen proizvoljnim `NodeId` i `ShardId`.
- `NodeId` i `ShardId`: tipovi oznaka čvorova i particija koji implementiraju `icode::Encode` i `icode::Decode`.
- `Error` i `Result`: obuhvaćaju pogrešna stanja poput praznog prstena, nevaljanog broja kanti, duplih čvorova i prekoračenja indeksa.

## Ovisnosti

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
