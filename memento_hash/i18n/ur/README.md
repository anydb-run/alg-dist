# memento_hash

کم از کم منتقلی اور بعد میں آنے والے سلاٹ کی بحالی کی حمایت کرنے والا MementoHash مستقل ہیش اور نوڈ روٹنگ رِنگ۔

JumpHash پر مبنی ہلکا پھلکا متبادل ریکارڈ ٹیبل؛ کسی بھی نوڈ کے آن لائن یا آف لائن ہونے پر صرف متاثرہ سلاٹس کا ڈیٹا منتقل ہوتا ہے، اس لیے ورچوئل نوڈ رِنگ اور بڑی میموری استعمال کی ضرورت نہیں۔ شناختی قسمیں براہِ راست `icode` بائنری انکوڈنگ اور ڈیکوڈنگ کی حمایت کرتی ہیں، `serde` پر انحصار نہیں۔

## استعمال کی مثال

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // براہِ راست JumpHash کے ذریعے 64 بکٹس میں نقش کریں۔
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash کسی بھی بکٹ کو ہٹانے اور بعد میں آنے والے سلاٹ کی بحالی کی حمایت کرتا ہے۔
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing کلیدوں اور شیئرز کو کسی بھی NodeId پر نقش کرتا ہے۔
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId اور ShardId، icode کے ذریعے انکوڈ اور ڈیکوڈ ہوتے ہیں، serde پر انحصار نہیں۔
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## انٹرفیس کی وضاحت

- `hash64`: کراس پلیٹ فارم تعیناتی 64 بِٹ سید والی ہیش فنکشن۔
- `jump_hash` اور `bucket_in`: بے حالت JumpHash بکٹنگ فنکشنز۔
- `MementoHash`: کسی بھی سلاٹ کو شامل یا حذف کرنے کی حمایت کرنے والا ہیش انجن، جو یک سمتی پن اور کم از کم منتقلی برقرار رکھتا ہے۔
- `NodeRing`: کسی بھی `NodeId` اور `ShardId` کے لیے تقسیم شدہ روٹنگ رِنگ۔
- `NodeId` اور `ShardId`: نوڈ اور شیئر شناختی اقسام جو `icode::Encode` اور `icode::Decode` کو نافذ کرتی ہیں۔
- `Error` اور `Result`: خالی رِنگ، غیر قانونی بکٹس کی تعداد، دہرائے گئے نوڈز اور انڈیکس اوورفلو جیسے خطائی حالات کو کور کرتے ہیں۔

## انحصارات

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
