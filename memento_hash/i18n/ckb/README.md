# memento_hash

هاشی هاوئاراستەیی و بازنەی ڕێنیشاندانی گره‌ی MementoHash کە پشتگیری لە کەمترین کۆچ و گەڕاندنەوەی خانەکان بە ڕیزبەندی دواوە-یەکەم دەکات.

لەسەر بنەمای JumpHash، تابلۆیەکی سووک بۆ تۆمارکردنی جێگرەوە زیاد دەکرێت؛ کاتێک هەر گره‌یەک چالاک یان ناچالاک دەبێت، تەنها داتای خانە کاریگەرکراوەکان کۆچی دەکات و پێویست بە بازنەی گره‌ی مەجازی یان بەکارهێنانی زۆری بیرگە نییە. جۆری ناساندن بە شێوەی بنەڕەتی پشتگیری لە کۆدکردن و کۆدشکاندنی باینەری `icode` دەکات و پشت بە `serde` نابەستێت.

## نموونەی بەکارهێنان

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // ڕاستەوخۆ بە JumpHash بۆ 64 خانە مەپ دەکرێت.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash پشتگیری لە لابردنی هەر خانەیەک و گەڕاندنەوەی ڕیزبەندی دواوە-یەکەم دەکات.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing کلید و پارچەکان بۆ هەر NodeIdێک مەپ دەکات.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId و ShardId بە icode کۆد و کۆدشکێن دەکرێن، پشت بە serde نییە.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## ڕوونکردنەوەی ڕووکارەکان

- `hash64`: فانکشنێکی هاشی 64-بیتیی دڵنیابەخش و پلاتفۆرم‌جێگیر کە لە دەستەواژەی دەستپێک بەکاردەهێنێت.
- `jump_hash` و `bucket_in`: فانکشنە بێ‌دۆخەکانی JumpHash بۆ دابەشکردن بە خانە.
- `MementoHash`: بزوێنەری هاشێک کە پشتگیری لە زیادکردن و لابردنی هەر خانەیەک دەکات و هاوئاراستەیی و کەمترین کۆچ دەپارێزێت.
- `NodeRing`: بازنەی ڕێنیشاندانی دابەشکراو بۆ هەر `NodeId` و `ShardId`ێک.
- `NodeId` و `ShardId`: جۆرەکانی ناساندنی گره‌ و پارچە کە `icode::Encode` و `icode::Decode` جێبەجێ دەکەن.
- `Error` و `Result`: دۆخە هەڵەکانی وەک بازنەی بەتاڵ، ژمارەی نایاسایی خانە، گره‌ی دووبارە و تێپەڕینی ئیندێکس دەپۆشن.

## پشتگیرییەکان

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
