# memento_hash

Минималдуу миграцияны жана «акыркы кирген — биринчи чыккан» уячаларын калыбына келтирүүнү колдогон MementoHash ырааттуу хэштеши жана түйүндөрдү багыттоо чегереси.

JumpHash негизинде жеңил алмаштыруу жазуулар таблицасы кеңейтилген: каалаган түйүн тармакка кошулганда же андан чыкканда, таасирленген уячалардын маалыматтары гана көчүрүлөт, ошондуктан виртуалдык түйүндөр чегереси жана көп эстелик талап кылынбайт. Белгилөө түрү `icode` бинардык коддоо-чечилүүсүн түздөн-түз колдойт жана `serde`ге көз каранды эмес.

## Колдонуу мисалы

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // JumpHash аркылуу түз эле 64 уячага хэштеңиз.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash каалаган уячаны алып салууну жана «акыркы кирген — биринчи чыккан» принципи боюнча калыбына келтирүүнү колдойт.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing ачкычтарды жана бөлүктөрдү каалаган NodeIdге хэштейт.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId жана ShardId `icode` аркылуу коддоо-чечилүүнү колдонот жана serdeге көз каранды эмес.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Интерфейстердин түшүндүрмөсү

- `hash64`: платформааралык детерминисттик, үрөндүү 64 биттик хэштеши функциясы.
- `jump_hash` жана `bucket_in`: абалсыз JumpHash уячаларга бөлүү функциялары.
- `MementoHash`: каалаган уячаны кошуу-алууну колдоп, монотондуулукту жана минималдуу миграцияны сактаган хэштеши кыймылдаткычы.
- `NodeRing`: каалаган `NodeId` жана `ShardId` үчүн арналган бөлүштүрүлгөн багыттоо чегереси.
- `NodeId` жана `ShardId`: `icode::Encode` жана `icode::Decode` интерфейстерин ишке ашырган түйүн жана бөлүк белгилөө түрлөрү.
- `Error` жана `Result`: бош чегерени, жараксыз уяча санын, кайталанган түйүндөрдү, индекстин ашып кетишин жана башка ката абалдарын камтыйт.

## Көз карандылыктар

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
