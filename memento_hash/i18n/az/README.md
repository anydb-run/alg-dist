# memento_hash

Minimum köçürməni və "son giren, ilk çıxan" yuvaların bərpasını dəstəkləyən MementoHash ardıcıllıqlı hashing və düyün marşrutlaşdırma halqası.

JumpHash əsasında yüngül əvəzetmə qeydləri cədvəli genişləndirilmişdir; istənilən düyün şəbəkəyə qoşulduqda və ya ondan çıxanda yalnız təsirlənən yuvaların məlumatları köçürülür, virtual düyün halqasına və böyük yaddaş tutumuna ehtiyac qalmır. Tanımlayıcı tipləri `serde`-dən asılı olmayaraq, `icode` ikili kodlaşdırma və açma funksiyalarını yerli şəkildə dəstəkləyir.

## İstifadə nümunəsi

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // JumpHash-dan birbaşa 64 vedrəyə xəritələmə üçün istifadə edin.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash istənilən vedrənin çıxarılmasını və "son giren, ilk çıxan" prinsipinə uyğun bərpasını dəstəkləyir.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing açarları və şarxları istənilən NodeId-yə xəritələyir.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId və ShardId `serde`-dən asılı olmayaraq `icode` vasitəsilə kodlaşdırılır və açılır.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Arayüz izahı

- `hash64`: platformalararası deterministik, toxumlu 64 bitlik hashing funksiyası.
- `jump_hash` və `bucket_in`: vəziyyətsiz JumpHash vedrələmə funksiyaları.
- `MementoHash`: istənilən yuvanın əlavə edilməsini və silinməsini dəstəkləyən, monotonluğu və minimum köçürməni qoruyan hashing mühərriki.
- `NodeRing`: istənilən `NodeId` və `ShardId` üçün nəzərdə tutulmuş paylanmış marşrutlaşdırma halqası.
- `NodeId` və `ShardId`: `icode::Encode` və `icode::Decode` interfeyslərini həyata keçirən düyün və şarx tanımlayıcı tipləri.
- `Error` və `Result`: boş halqa, qeyri-müəyyən vedrə sayı, təkrarlanan düyünlər və indeks daşması kimi xəta vəziyyətlərini əhatə edir.

## Asılılıqlar

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
