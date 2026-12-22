# memento_hash

MementoHash samræmislykilhugun og hnútarútuhringur sem styður lágmarksflutning og endurheimt staða með síðast inn settu fyrst.

Á grundvelli JumpHash er smíðað létt skiptiskrá, þannig að þegar hnútur kemur á netið eða fer af því flytjast aðeins gögnin á þeim stöðum sem er haft áhrif á, án þess að þörf sé á hringi með sýndarhnútum eða mikilli minnisnotkun. Auðkennagerðin styður innbyggða tvíundarkóðun og afkóðun `icode` og treystir ekki á `serde`.

## Notkunardæmi

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Notið JumpHash beint til að skilgreina á 64 skúffur.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash styður fjarlægingu hvaðrar skúffu sem er og endurheimt með síðast inn settu fyrst.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing myndar lykla og skiptingu á hvaða NodeId sem er.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId og ShardId eru kóðuð og afkóðuð með icode, án treystingar á serde.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Umskiptalýsing

- `hash64`: Vettvangsóháð, ákveðin 64 bita hlykkjareita með fræi.
- `jump_hash` og `bucket_in`: Ástandslaust JumpHash-fall til skúffuskiptingar.
- `MementoHash`: Hlykkjareitavél sem styður viðbætingu og fjarlægingu hvaðrar staðar sem er og viðheldur einhalla eiginleika og lágmarksflutningi.
- `NodeRing`: Dreifður rútuhringur fyrir hvaða `NodeId` og `ShardId` sem er.
- `NodeId` og `ShardId`: Auðkennagerðir hnúta og skiptinga sem uppfylla `icode::Encode` og `icode::Decode`.
- `Error` og `Result`: Fela villustöður á borð við tómann hring, ógildan skúffufjölda, endurteknna hnúta og ofurflutning vísis.

## Háðanir

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
