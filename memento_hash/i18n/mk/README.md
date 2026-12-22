# memento_hash

Конзистентно хеширање и рутинг прстен на MementoHash со минимално пренесување и враќање на слотови по принципот „последен влегол, прв излезол".

Врз основа на JumpHash е изградена лесна табела за евидентирање на замените: при поврзување или исклучување на кој било јазол, се пренесуваат само податоците од засегнатите слотови, без потреба од виртуелен прстен со јазли и голема меморија. Типот за идентификатори вградено го поддржува бинарното кодирање и декодирање со `icode`, без зависност од `serde`.

## Пример за употреба

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Директно мапирање на 64 кофи со JumpHash.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash поддржува отстранување на произволни кофи и враќање по принципот „последен влегол, прв излезол".
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing ги мапира клучевите и шардовите на произволен NodeId.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId и ShardId се кодираат и декодираат со icode, без зависност од serde.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Опис на интерфејсите

- `hash64`: детерминистичка 64-битна хеш-функција со семе, погодна за повеќе платформи.
- `jump_hash` и `bucket_in`: функција за распределба во кофи без зачувување состојба, заснована на JumpHash.
- `MementoHash`: хеш-механизам што поддржува додавање и бришење на произволни слотови, задржувајќи ја монотоноста и минималното пренесување.
- `NodeRing`: дистрибуиран рутинг прстен наменет за произволни `NodeId` и `ShardId`.
- `NodeId` и `ShardId`: типови за идентификатори на јазли и шардови што ги имплементираат `icode::Encode` и `icode::Decode`.
- `Error` и `Result`: ги опфаќаат грешките како празен прстен, неважечки број кофи, дуплирани јазли и прелевање на индексот.

## Зависности

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
