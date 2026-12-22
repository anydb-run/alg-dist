# memento_hash

Согласованное хеширование и кольцевая маршрутизация узлов MementoHash с минимальной миграцией и восстановлением слотов по принципу LIFO.

На основе JumpHash реализована лёгкая таблица записей о заменах: при подключении или отключении любого узла мигрируются данные только затронутых слотов, без кольцевой структуры виртуальных узлов и больших затрат памяти. Типы идентификаторов нативно поддерживают бинарное кодирование/декодирование `icode` без зависимости от `serde`.

## Пример использования

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Непосредственно отображаем ключи в 64 корзины через JumpHash.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash поддерживает удаление любой корзины и восстановление по принципу LIFO.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing отображает ключи и шарды в произвольный NodeId.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId и ShardId кодируются/декодируются через icode, без зависимости от serde.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Описание интерфейсов

- `hash64`: детерминированная 64-битная хэш-функция с семенем, работающая на разных платформах.
- `jump_hash` и `bucket_in`: функции распределения по корзинам на основе JumpHash без состояния.
- `MementoHash`: хэш-движок, поддерживающий добавление и удаление любых слотов с сохранением монотонности и минимальной миграции.
- `NodeRing`: распределённое кольцевое маршрутизирование для произвольных `NodeId` и `ShardId`.
- `NodeId` и `ShardId`: типы идентификаторов узлов и шардов, реализующие `icode::Encode` и `icode::Decode`.
- `Error` и `Result`: охватывают такие ошибки, как пустое кольцо, недопустимое число корзин, дублирующиеся узлы и переполнение индекса.

## Зависимости

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
