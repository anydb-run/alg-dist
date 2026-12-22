# memento_hash

Минималды көшіруді және соңынан енгізілген слоттарды қалпына келтіруді қолдайтын MementoHash үйлесімді хеші мен түйіндерді бағыттау сақинасы.

JumpHash негізінде жеңіл алмастыру жазбалары кестесі кеңейтілген: кез келген түйін желіге қосылғанда немесе одан шыққанда тек әсерленген слоттардың деректері көшіріледі, виртуалды түйіндер сақинасы мен көп жад қажет емес. Идентификатор түрлері `serde`-ге тәуелсіз түрде `icode` бинарлық кодтауы мен декодтауын туынан қолдайды.

## Қолдану мысалы

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // JumpHash арқылы тікелей 64 орамға бейнелеу.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash кез келген орамды алып тастауды және соңынан енгізілгендерді қалпына келтіруді қолдайды.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing кілттер мен бөліктерді кез келген NodeId-ге бейнелейді.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId және ShardId icode арқылы кодталады және декодталады, serde-ге тәуелді емес.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Интерфейс сипаттамасы

- `hash64`: платформааралық детерминирленген, тұқымы бар 64 биттік хеш функциясы.
- `jump_hash` және `bucket_in`: күйсіз JumpHash бөліктеу функциялары.
- `MementoHash`: кез келген слотты қосу мен жоюды қолдайтын, монотондылық пен минималды көшіруді сақтайтын хеш қозғалтқышы.
- `NodeRing`: кез келген `NodeId` және `ShardId` үшін үлестірілген бағыттау сақинасы.
- `NodeId` және `ShardId`: `icode::Encode` және `icode::Decode` интерфейстерін іске асыратын түйін және бөлік идентификатор түрлері.
- `Error` және `Result`: бос сақина, жарамсыз орам саны, қайталанатын түйіндер және индекстің тасу сияқты қателік күйлерін қамтиды.

## Тәуелділіктер

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
