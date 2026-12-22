# memento_hash

MementoHashi konsistentne haashing ja sõlmering, mis toetab minimaalset migreerimist ning viimati lisatud slottide taastamist.

JumpHashi põhjal laiendatud kerge asenduslogi: mis tahes sõlme lisamisel või eemaldamisel migreeritakse ainult mõjutatud slottide andmed, ilma et oleks vaja virtuaalset sõlmeringi ega suurt mälukulu. Tunnustüübid toetavad kohapeal `icode` binaarset kodeerimist ja dekodeerimist, ilma `serde`-st sõltumata.

## Kasutusnäide

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Kasuta otse JumpHashi 64 ämbrisse kaardistamiseks.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash toetab mis tahes ämbri eemaldamist ja viimati lisatute taastamist.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing kaardistab võtmed ja jaotised mis tahes NodeId-dele.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId ja ShardId kasutavad icode kodeerimist ning dekodeerimist, ilma serde sõltuvuseta.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Liidese kirjeldus

- `hash64`: platvormidevaheline deterministlik 64-bitine seemnega haashingifunktsioon.
- `jump_hash` ja `bucket_in`: olekuvabad JumpHashi ämbrifunktsioonid.
- `MementoHash`: haashingimootor, mis toetab mis tahes slottide lisamist ja eemaldamist, säilitades monotoonsuse ja minimaalse migreerimise.
- `NodeRing`: jaotatud marsruudiring, mis töötab mis tahes `NodeId`-de ja `ShardId`-dega.
- `NodeId` ja `ShardId`: sõlme- ja jaotistunniste tüübid, mis rakendavad `icode::Encode` ja `icode::Decode`.
- `Error` ja `Result`: hõlmavad selliseid veaolukordi nagu tühi ring, ebaõige ämbrite arv, korduvad sõlmed ja indeksi ülevool.

## Sõltuvused

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
