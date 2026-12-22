# memento_hash

MementoHash konsistentno hasiranje in vozliščni rutirni krog s podporno za minimalno migracijo in obnovitev rež po načelu LIFO.

Na podlagi JumpHasha razširjena lahka tabela za beleženje nadomestitev; ko se poljubno vozlišče poveže ali izklopi, se migrirajo le podatki iz prizadetih rež, brez kroga s virtualnimi vozlišči in velike porabe pomnilnika. Tipi oznak izvorno podpirajo binarno kodiranje in dekodiranje `icode`, brez odvisnosti od `serde`.

## Primer uporabe

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Neposredno preslikava na 64 kopic z JumpHashom.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash podpira odstranjevanje poljubnih kopic in obnovitev po načelu LIFO.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing preslikuje ključe in fragmente na poljubni NodeId.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId in ShardId se kodirata in dekodirata z icode, brez odvisnosti od serde.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Opis vmesnikov

- `hash64`: deterministična 64-bitna hasirna funkcija s semeni, deluje na več platformah.
- `jump_hash` in `bucket_in`: brezstanjski funkciji za razvrščanje v kopicah z JumpHashom.
- `MementoHash`: hasirski mehanizem, ki podpira dodajanje in odstranjevanje poljubnih rež ter ohranja monotonost in minimalno migracijo.
- `NodeRing`: porazdeljeni rutirni krog za poljubne `NodeId` in `ShardId`.
- `NodeId` in `ShardId`: tipa za oznake vozlišč in fragmentov, ki izvajata `icode::Encode` in `icode::Decode`.
- `Error` in `Result`: pokrivata napake, kot so prazen krog, neveljavno število kopic, podvojena vozlišča in preliv indeksa.

## Odvisnosti

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
