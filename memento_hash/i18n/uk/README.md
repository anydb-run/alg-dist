# memento_hash

Узгоджене хешування MementoHash і кільце маршрутизації вузлів із підтримкою мінімальної міграції та відновлення слотів за принципом «останнім прийшов — першим вийшов».

На основі JumpHash розширено легку таблицю записів заміни: під час підключення або відключення будь-якого вузла мігруються дані лише з зачеплених слотів, без потреби в кільці віртуальних вузлів і великому споживанні пам’яті. Типи ідентифікаторів нативно підтримують бінарне кодування/декодування `icode` без залежності від `serde`.

## Приклад використання

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Безпосередньо відображаємо ключі на 64 відерця за допомогою JumpHash.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash підтримує видалення будь-якого відерця та відновлення за принципом «останнім прийшов — першим вийшов».
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing відображає ключі та шарди на будь-який NodeId.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId і ShardId кодуються/декодуються за допомогою icode без залежності від serde.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Опис інтерфейсів

- `hash64`: детермінована 64-бітова хеш-функція з насінням, що працює на різних платформах.
- `jump_hash` та `bucket_in`: безстатеві функції розподілу за відерцями на основі JumpHash.
- `MementoHash`: хеш-рушій, що підтримує додавання й видалення будь-яких слотів із збереженням монотонності та мінімальної міграції.
- `NodeRing`: розподілене кільце маршрутизації для довільних `NodeId` і `ShardId`.
- `NodeId` та `ShardId`: типи ідентифікаторів вузлів і шардів, що реалізують `icode::Encode` і `icode::Decode`.
- `Error` та `Result`: охоплюють такі помилкові стани, як порожнє кільце, недопустима кількість відерець, дублікати вузлів і переповнення індексу.

## Залежності

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
