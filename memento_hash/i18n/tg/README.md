# memento_hash

MementoHash — хэшикунии консистентӣ ва ҳалқаи роҳёбии гиреҳҳо, ки мигратсияи минималӣ ва барқароркунии слотҳо бо усули охирин даромада, аввалин баромаданро дастгирӣ мекунад.

Дар асоси JumpHash ҷадвали сабукбарадори сабтҳои ивазкунӣ ташкил дода шудааст: ҳангоми ба тӯр пайваст ё аз он ҷудо шудани ҳар як гиреҳ танҳо додаҳои слотҳои таъсирёфта мигратсия мешаванд ва ҳалқаи гиреҳҳои виртуалӣ ё истифодаи зиёди хотира зарур нест. Навъи шиноснома бевосита кодировка ва декодировкаи байнии `icode`-ро дастгирӣ мекунад ва ба `serde` вобаста нест.

## Мисоли истифода

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Бевосита бо JumpHash ба 64 ковоки мутаносиб кардан.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash хориҷ кардани ҳар як ковоки ва барқароркунии онҳо бо усули охирин даромада, аввалин баромаданро дастгирӣ мекунад.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing калидҳо ва шартҳоро ба ҳар як NodeId мутаносиб мекунад.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId ва ShardId бо icode кодировка ва декодировка мешаванд ва ба serde вобаста нестанд.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Шарҳи интерфейсҳо

- `hash64`: функсияи хэши муайянкунаи 64-битаи байниплатформавӣ бо тухм.
- `jump_hash` ва `bucket_in`: функсияҳои беҳолати ковокибандии JumpHash.
- `MementoHash`: муҳаррики хэшикунӣ, ки илова ва ҳазфи ҳар як слотро бо нигоҳ доштани монотоният ва мигратсияи минималӣ дастгирӣ мекунад.
- `NodeRing`: ҳалқаи роҳёбии тақсимшуда барои ҳар як `NodeId` ва `ShardId`.
- `NodeId` ва `ShardId`: навъҳои шиносномаи гиреҳ ва шарт, ки `icode::Encode` ва `icode::Decode`-ро амалӣ мекунанд.
- `Error` ва `Result`: ҳолатҳои хато, аз ҷумла ҳалқаи холӣ, шумораи ғайриқонунии ковокиҳо, гиреҳҳои такрорӣ ва зиёдшавии индексро фаро мегиранд.

## Вобастагиҳо

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
