# memento_hash

MementoHash прстен за конзистентно хеширање и рутовање чворова који подржава минималну миграцију и враћање слотова по принципу „последњи ушао, први изашао".

На основу JumpHash-а проширена је лака табела за евидентирање замена: при повезивању или одвајању било ког чвора мигрирају се само подаци из погођених слотова, без прстена виртуелних чворова и велике потрошње меморије. Типови идентификатора изворно подржавају бинарно кодирање и декодирање помоћу `icode`, без зависности од `serde`.

## Пример употребе

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Директно мапирање на 64 кадра помоћу JumpHash-а.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash подржава уклањање било ког кадра и враћање по принципу „последњи ушао, први изашао".
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing мапира кључеве и шаре на било који NodeId.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId и ShardId кодирају се и декодирају помоћу icode, без serde зависности.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Опис интерфејса

- `hash64`: детерминистичка 64-битна хеш-функција са засејивањем, доступна на свим платформама.
- `jump_hash` и `bucket_in`: безстање функције за распоређивање у кадрове помоћу JumpHash-а.
- `MementoHash`: хеш-мотор који подржава додавање и уклањање било ког слота уз очување монотоности и минималне миграције.
- `NodeRing`: дистрибуирани прстен за рутовање намењен било којим `NodeId` и `ShardId`.
- `NodeId` и `ShardId`: типови идентификатора чворова и шарева који реализују `icode::Encode` и `icode::Decode`.
- `Error` и `Result`: обухватају стања грешака као што су празан прстен, неважећи број кадрова, дупли чворови и преливање индекса.

## Зависности

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
