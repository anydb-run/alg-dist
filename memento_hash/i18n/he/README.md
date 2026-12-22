# memento_hash

משתלשלות רציפה של MementoHash והקפת ניתוב צמתים, התומכות בהעברה מינימלית ובשחזור חריצים לפי עקרון LIFO.

על בסיס JumpHash, מורחב באמצעות טבלת רישום החלפה קלת משקל. כאשר צומת כלשהו נכנס או יוצא, רק הנתונים שבחריצים המושפעים מועברים, ללא צורך בהקפת צמתים וירטואליים או בצריכת זיכרון גדולה. סוגי המזהים תומכים מקורית בקידוד ופירוק בינארי של `icode`, ללא תלות ב-`serde`.

## דוגמת שימוש

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // מיופך ישירות ל-64 דליים באמצעות JumpHash.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash תומכת בהסרת כל דלי ובשחזור לפי עקרון LIFO.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing מפתח מפתחות ורסיסים לכל NodeId.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId ו-ShardId משתמשים בקידוד/פירוק של icode, ללא תלות ב-serde.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## תיאור הממשק

- `hash64`: פונקציית השתלשלות דטרמיניסטית בת 64 סיביות עם זרע, הפועלת על פני פלטפורמות.
- `jump_hash` ו-`bucket_in`: פונקציות חלוקה לדליים באמצעות JumpHash ללא מצב.
- `MementoHash`: מנוע השתלשלות התומך בהוספה והסרה של כל חריץ, תוך שמירה על מונוטוניות והעברה מינימלית.
- `NodeRing`: הקפת ניתוב מבוזרת המותאמת לכל `NodeId` ו-`ShardId`.
- `NodeId` ו-`ShardId`: סוגי מזהים לצמתים ולרסיסים המיישמים את `icode::Encode` ואת `icode::Decode`.
- `Error` ו-`Result`: מכסים מצבי שגיאה כגון הקפה ריקה, מספר דליים בלתי חוקי, צמתים כפולים ושפיכת אינדקס.

## תלויות

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
