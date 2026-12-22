# memento_hash

MementoHash — кансістэнтнае хэшаванне і вузлавы маршрутны цыкл з падтрымкай мінімальнай міграцыі і аднаўлення слотаў паводле прынцыпу LIFO.

На аснове JumpHash створана лёгкая табліца запісаў замены: пры далучэнні або адключэнні любога вузла мігруюць толькі даныя з затраніраваных слотаў, без неабходнасці ў цыкле віртуальных вузлоў і вялікім выкарыстанні памяці. Тып ідэнтыфікатараў натывна падтрымлівае бінарнае кадаванне і дэкадаванне `icode` і не залежыць ад `serde`.

## Прыклад выкарыстання

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Наўпрост адлюстроўваем JumpHash на 64 вёдры.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash падтрымлівае выдаленне любых вёдраў і аднаўленне паводле прынцыпу LIFO.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing адлюстроўвае ключы і шарды на любы NodeId.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId і ShardId кадуецца і дэкодуецца праз icode, без залежнасці ад serde.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Апісанне інтэрфейсаў

- `hash64`: крос-платформавая дэтэрмінаваная 64-бітная хэш-функцыя з насеннем.
- `jump_hash` і `bucket_in`: безстанавыя функцыі JumpHash для размеркавання па вёдрах.
- `MementoHash`: хэш-рухавік, які падтрымлівае дадаванне і выдаленне любых слотаў з захаваннем манатоннасці і мінімальнай міграцыі.
- `NodeRing`: размеркаваны маршрутны цыкл для любых `NodeId` і `ShardId`.
- `NodeId` і `ShardId`: тыпы ідэнтыфікатараў вузлоў і шардаў, якія рэалізуюць `icode::Encode` і `icode::Decode`.
- `Error` і `Result`: ахопліваюць памылковыя станы, такія як пусты цыкл, недапушчальная колькасць вёдраў, дублюючыяся вузлы і перапаўненне індексаў.

## Залежнасці

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
