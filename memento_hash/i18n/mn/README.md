# memento_hash

Минимал шилжилт болон сүүлд орсон слотыг сэргээх дэмжлэгтэй MementoHash нийцтэй хаш болон зангилааны маршрутын хүрээ.

JumpHash-д тулгуурлан хөнгөн солих бүртгэлийн хүснэгт өргөтгөсөн бөгөөд дурын зангилаа ажиллагаанд орох эсвэл гарах үед зөвхөн нөлөөлөгдсөн слотын өгөгдөл шилжинэ. Виртуал зангилааны хүрээ болон их хэмжээний санах ойн зарцуулалт шаардлагагүй. Таньжигчийн төрөл нь `serde`-ээс хамаарахгүйгээр `icode` хоёртын кодчлол, тайланчлалыг угаасаа дэмждэг.

## Хэрэглээний жишээ

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // JumpHash-ыг шууд 64 хувинд зураглахад ашиглана.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash нь дурын хувинг хасаж, сүүлд орсныг сэргээх дэмжлэгтэй.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing нь түлхүүр болон хэсгийг дурын NodeId-д зураглана.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId болон ShardId нь icode-оор кодчлогдож, тайланчлагддаг бөгөөд serde-ээс хамаарахгүй.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Интерфейсийн тайлбар

- `hash64`: Платформоос үл хамаарах, тогтмол 64 битийн үрэлтэй хаш функц.
- `jump_hash` болон `bucket_in`: Төлөвгүй JumpHash хувинд хуваах функцүүд.
- `MementoHash`: Дурын слотыг нэмж, хасаж болох бөгөөд монотон чанар болон минимал шилжилтийг хадгалдаг хаш хөдөлгүүр.
- `NodeRing`: Дурын `NodeId` болон `ShardId`-д чиглэсэн тархсан маршрутын хүрээ.
- `NodeId` болон `ShardId`: `icode::Encode` болон `icode::Decode`-ыг хэрэгжүүлсэн зангилаа болон хэсгийн таньжигчийн төрөл.
- `Error` болон `Result`: Хоосон хүрээ, буруу хувиний тоо, давхардсан зангилаа, индексийн хэтэрсэн байдал зэрэг алдааны төлөвийг хамарна.

## Хамаарал

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
