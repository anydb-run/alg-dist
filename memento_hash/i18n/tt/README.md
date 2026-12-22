# memento_hash

Минималь күчерүне һәм LIFO буенча слотларны торгызуны хуплаучы MementoHash конзистент хэшлау һәм төеннәр юнәлтү боҗрасы.

JumpHash нигезендә җиңел алыштыру язмалары таблицасы төзелә; теләсә кайсы төен челтәргә кергәндә яки аннан чыкканда зыян күргән слотларның мәгълүматлары гына күчерелә, виртуаль төеннәр боҗрасына һәм зур хәтер кулланылышына ихтыяҗ юк. Идентификатор төрләре `icode` икеле кодлау-кодтан чыгаруны турыдан-туры хуплый, `serde`-га бәйле түгел.

## Куллану мисалы

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // JumpHash-ны турыдан-туры 64 чүлмәккә бәйләгез.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash теләсә кайсы чүлмәкне алып ташлауны һәм LIFO буенча торгызуны хуплый.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing ачкычларны һәм шардларны теләсә кайсы NodeId-га бәйли.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId һәм ShardId `icode` ярдәмендә кодлана һәм кодтан чыгарыла, `serde`-га бәйлелек юк.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Интерфейслар аңлатмасы

- `hash64`: платформаара детерминистик, орлык белән 64 битле хэш-функция.
- `jump_hash` һәм `bucket_in`: хәлсез JumpHash чүлмәкләргә бүлү функцияләре.
- `MementoHash`: теләсә кайсы слотны өстәүне һәм бетерүне хуплаучы, монотонлыкны һәм минималь күчерүне саклаучы хэш-двигатель.
- `NodeRing`: теләсә кайсы `NodeId` һәм `ShardId` өчен бүленгән юнәлтү боҗрасы.
- `NodeId` һәм `ShardId`: `icode::Encode` һәм `icode::Decode` гамәлгә ашыручы төен һәм шард идентификаторы төрләре.
- `Error` һәм `Result`: буш боҗра, ярамас чүлмәк саны, кабатланган төеннәр һәм индекс ташып чыгу кебек хата халәтләрен колачлый.

## Бәйлелекләр

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
