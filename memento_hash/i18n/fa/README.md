# memento_hash

MementoHash، حلقهٔ مسیریابی گره‌ای مبتنی بر هشِ همگن که از کمینهٔ انتقال داده و بازیابی اسلات‌ها به‌ترتیب وارونه (LIFO) پشتیبانی می‌کند.

بر پایهٔ JumpHash، جدول سبکِ ثبت جایگزینی گسترش یافته است؛ هنگام اضافه یا حذف هر گره، تنها داده‌های اسلات‌های متأثر منتقل می‌شوند و نیازی به حلقهٔ گره‌های مجازی یا مصرف حافظهٔ زیاد نیست. انواع شناسه به‌طور بومی از رمزگذاری و رمزگشایی باینری `icode` پشتیبانی می‌کنند و به `serde` وابسته نیستند.

## مثال استفاده

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // مستقیماً با JumpHash به 64 سطل نگاشت کنید.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash از حذف هر سطل و بازیابی به‌ترتیب وارونه پشتیبانی می‌کند.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing کلیدها و بخش‌ها را به هر NodeId نگاشت می‌کند.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId و ShardId با icode رمزگذاری و رمزگشایی می‌شوند و به serde وابسته نیستند.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## توضیحات رابط

- `hash64`： تابع هشِ تعیین‌شده و چندسکویی 64 بیتی با بذر.
- `jump_hash` و `bucket_in`： تابع‌های بدون حالتِ سطل‌بندی JumpHash.
- `MementoHash`： موتور هشی که افزودن یا حذف هر اسلات را با حفظ یکنواختی و کمینه‌بودن انتقال داده پشتیبانی می‌کند.
- `NodeRing`： حلقهٔ مسیریابی توزیع‌شده برای هر `NodeId` و `ShardId`.
- `NodeId` و `ShardId`： انواع شناسهٔ گره و بخش که `icode::Encode` و `icode::Decode` را پیاده‌سازی می‌کنند.
- `Error` و `Result`： وضعیت‌های خطا از جمله حلقهٔ خالی، تعداد نامعتبر سطل‌ها، گره‌های تکراری و سرریز شاخص را پوشش می‌دهند.

## وابستگی‌ها

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
