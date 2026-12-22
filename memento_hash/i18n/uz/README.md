# memento_hash

Mintoq migratsiyani va «keyin kirgan — birinchi chiqadi» tartibida slotlarni tiklashni qoʻllab-quvvatlaydigan MementoHash konsistent qidiruv hamda tugunlar yoʻnaltirish halqasi.

JumpHash asosida yengil almashtirish yozuvlari jadvali kengaytirilgan: istalgan tugun tizimga ulangan yoki undan uzilganda faqat taʼsirlangan slotlardagi maʼlumotlar koʻchiriladi, virtual tugunlar halqasi va katta xotira ajratish talab etilmaydi. Identifikator turlari `serde` ga bogʻlanmasdan `icode` ikkilik kodlash-dekodlashni mahalliy qoʻllab-quvvatlaydi.

## Ishlatish misoli

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // JumpHashʼdan toʻgʻridan-toʻgʻri 64 ta kovakka tasodiflashtirish.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash istalgan kovakni olib tashlashni va «keyin kirgan — birinchi chiqadi» tartibida tiklashni qoʻllab-quvvatlaydi.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing kalitlar va shardlarni istalgan NodeIdʼga tasodiflashtiradi.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId va ShardId `serde` ga bogʻlanmasdan `icode` orqali kodlanadi-dekodlanadi.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Interfeyslarning tavsifi

- `hash64`: platformalararo deterministik, urugʻli 64 bitli qidiruv funksiyasi.
- `jump_hash` va `bucket_in`: holat saqlamaydigan JumpHash kovaklash funksiyalari.
- `MementoHash`: istalgan slotni qoʻshish va olib tashlashni, shuningdek monotonlikni hamda minimal migratsiyani saqlab qoladigan qidiruv mexanizmi.
- `NodeRing`: istalgan `NodeId` va `ShardId` uchun moʻljallangan taqsimlangan yoʻnaltirish halqasi.
- `NodeId` va `ShardId`: `icode::Encode` hamda `icode::Decode` interfeyslarini amalga oshiruvchi tugun va shard identifikatorlari.
- `Error` va `Result`: boʻsh halqa, nojoʻya kovaklar soni, takroriy tugunlar, indeks oshib ketishi kabi xatolik holatlarini qamrab oladi.

## Bogʻliqliklar

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
