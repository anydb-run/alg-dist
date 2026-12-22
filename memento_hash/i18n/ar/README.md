# memento_hash

دعم MementoHash للتجزئة المتسقة وحلقة توجيه العقد مع الحد الأدنى من عمليات الترحيل واستعادة الخانات بترتيب آخر الداخلين أول الخارجين.

يعتمد على JumpHash لتوسيع جدول سجلات استبدال خفيف الوزن؛ فعند دخول أي عقدة أو خروجها تُرحّل فقط بيانات الخانات المتأثرة، دون الحاجة إلى حلقة عقد افتراضية أو استهلاك كبير للذاكرة. يدعم نوع المعرّف أصلاً ترميز `icode` الثنائي وفك ترميزه، ولا يعتمد على `serde`.

## أمثلة الاستخدام

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // استخدم JumpHash مباشرةً للتجزئة إلى 64 دلوًا.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // تدعم MementoHash إزالة أي دلو واستعادته بترتيب آخر الداخلين أول الخارجين.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // تقوم NodeRing بتجزئة المفاتيح والأجزاء إلى أي NodeId.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // يُستخدم icode لترميز NodeId وShardId وفك ترميزهما، دون الاعتماد على serde.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## شرح الواجهات

- `hash64`: دالة تجزئة 64 بت حتمية عبر المنصات ومعتمدة على بذرة.
- `jump_hash` و`bucket_in`: دالتا تجزئة الدلاء بلا حالة باستخدام JumpHash.
- `MementoHash`: محرك تجزئة يدعم إضافة أي خانة أو حذفها مع الحفاظ على الرتابة والحد الأدنى من الترحيل.
- `NodeRing`: حلقة توجيه موزعة موجهة إلى أي `NodeId` و`ShardId`.
- `NodeId` و`ShardId`: نوعا معرّف العقدة والجزء اللذان يطبقان `icode::Encode` و`icode::Decode`.
- `Error` و`Result`: يغطيان حالات الخطأ مثل الحلقة الفارغة وعدد الدلاء غير الصالح والعقد المكررة وتجاوز سعة الفهرس.

## التبعيات

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
