# memento_hash

Minimum taşıma ve LIFO yuva kurtarma destekli MementoHash tutarlı karma ve düğüm yönlendirme halkası.

JumpHash tabanlı hafif bir değiştirme kaydı tablosu; herhangi bir düğüm çevrimiçi/çevrimdışı olduğunda yalnızca etkilenen yuvalardaki veriler taşınır, sanal düğüm halkası ve yüksek bellek kullanımı gerekmez. Tanımlayıcı türü, `serde` bağımlılığı olmaksızın yerel olarak `icode` ikili kodlama/çözmelemeyi destekler.

## Kullanım örneği

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // JumpHash ile doğrudan 64 kovaya eşleyin.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash, herhangi bir kovanın çıkarılmasını ve LIFO kurtarmayı destekler.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing, anahtarları ve parçaları herhangi bir NodeId'ye eşler.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId ve ShardId, serde bağımlılığı olmaksızın icode ile kodlanır ve çözülür.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Arayüz açıklaması

- `hash64`: Platformlar arası deterministik, tohumlu 64 bit karma fonksiyonu.
- `jump_hash` ve `bucket_in`: Durumsuz JumpHash kovaya ayırma fonksiyonları.
- `MementoHash`: Monotonluğu ve minimum taşımayı korurken herhangi bir yuvanın eklenip çıkarılmasını destekleyen karma motoru.
- `NodeRing`: Herhangi bir `NodeId` ve `ShardId` için dağıtık yönlendirme halkası.
- `NodeId` ve `ShardId`: `icode::Encode` ve `icode::Decode` uygulayan düğüm ve parça tanımlayıcı türleri.
- `Error` ve `Result`: Boş halka, geçersiz kova sayısı, yinelenen düğüm ve indeks taşması gibi hata durumlarını kapsar.

## Bağımlılıklar

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
