# memento_hash

Конзистентно хеширане и ринг за маршрутизация на възли MementoHash, поддържащи минимално прехвърляне и възстановяване на слотовете по принципа „последен влязъл, първи излязъл“.

Въз основа на JumpHash е разширена лека таблица за записи на заместване: при включване или изключване на произволен възел се мигрират данните само от засегнатите слотове, без нужда от ринг с виртуални възли и голямо паметно потребление. Типовете за идентификатори подкрепят нативно бинарно кодиране/декодиране чрез `icode`, без зависимост от `serde`.

## Пример за употреба

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Използваме директно JumpHash за мапиране към 64 кофи.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash поддържа премахване на произволни кофи и възстановяване по принципа „последен влязъл, първи излязъл“.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing мапира ключовете и партициите към произволен NodeId.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId и ShardId се кодират/декодират с icode, без зависимост от serde.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Описание на интерфейсите

- `hash64`: детерминирана 64-битова хеш-функция с семе, работеща на различни платформи.
- `jump_hash` и `bucket_in`: безсъстоятелни функции за разпределяне в кофи чрез JumpHash.
- `MementoHash`: хеш-двигател, който поддържа добавяне и премахване на произволни слотове, като запазва монотонност и минимално прехвърляне.
- `NodeRing`: разпределен ринг за маршрутизация, предназначен за произволни `NodeId` и `ShardId`.
- `NodeId` и `ShardId`: типове за идентификатори на възли и партиции, реализиращи `icode::Encode` и `icode::Decode`.
- `Error` и `Result`: обхващат грешни състояния като празен ринг, невалиден брой кофи, дублирани възли и преливане на индекса.

## Зависимости

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
