# memento_hash

MementoHash แฮชแบบคอนซิสเทนซีพร้อมริงรูทติ้งโหนด รองรับการจัดย้ายข้อมูลขั้นต่ำและการกู้คืนสล็อตแบบเข้าทีหลังออกก่อน (LIFO)

ขยายจาก JumpHash ด้วยตารางบันทึกการแทนที่แบบเบาweight เมื่อโหนดใดก็ตามออนไลน์หรือออฟไลน์ จะมีเฉพาะข้อมูลในสล็อตที่ได้รับผลกระทบเท่านั้นที่ถูกย้าย โดยไม่จำเป็นต้องใช้ริงโหนดเสมือนหรือใช้หน่วยความจำจำนวนมาก ประเภทตัวระบุรองรับการเข้ารหัส/ถอดรหัสไบนารี `icode` โดยตรง โดยไม่พึ่งพา `serde`

## ตัวอย่างการใช้งาน

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // ใช้ JumpHash แมปไปยังบัคเก็ต 64 บัคเก็ตโดยตรง
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash รองรับการถอดบัคเก็ตใดก็ได้และการกู้คืนแบบเข้าทีหลังออกก่อน
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing จะแมปกุญแจและชาร์ดไปยัง NodeId ใดก็ได้
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId และ ShardId ใช้การเข้ารหัส/ถอดรหัส icode โดยไม่พึ่งพา serde
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## คำอธิบายอินเทอร์เฟซ

- `hash64`: ฟังก์ชันแฮช 64 บิตแบบมี seed ที่ให้ผลลัพธ์แน่นอนและทำงานข้ามแพลตฟอร์ม
- `jump_hash` และ `bucket_in`: ฟังก์ชันแบ่งบัคเก็ต JumpHash แบบไม่มีสถานะ
- `MementoHash`: เอนจินแฮชที่รองรับการเพิ่ม/ลบสล็อตใดก็ได้ โดยยังคงรักษาความเป็นโมโนโทนและการย้ายข้อมูลขั้นต่ำไว้
- `NodeRing`: ริงสำหรับกำหนดเส้นทางแบบกระจายที่รองรับ `NodeId` และ `ShardId` ใดก็ได้
- `NodeId` และ `ShardId`: ประเภทตัวระบุโหนดและชาร์ดที่ implement `icode::Encode` และ `icode::Decode`
- `Error` และ `Result`: ครอบคลุมสถานะข้อผิดพลาด เช่น ริงว่าง จำนวนบัคเก็ตไม่ถูกต้อง โหนดซ้ำ และดัชนีล้น

## ตัวพึ่งพา

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
