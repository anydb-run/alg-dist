# memento_hash

MementoHash, vòng băm nhất quán và định tuyến nút hỗ trợ di trú tối thiểu và khôi phục slot theo cơ chế LIFO.

Dựa trên JumpHash, mở rộng thành bảng ghi thay thế nhẹ; khi bất kỳ nút nào trực tuyến hoặc ngoại tuyến, chỉ dữ liệu của các slot bị ảnh hưởng mới được di trú, không cần vòng nút ảo hay chiếm nhiều bộ nhớ. Kiểu định danh hỗ trợ sẵn mã hóa/giải mã nhị phân `icode`, không phụ thuộc vào `serde`.

## Ví dụ sử dụng

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Dùng trực tiếp JumpHash để ánh xạ tới 64 bucket.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash hỗ trợ loại bỏ bất kỳ bucket nào và khôi phục theo cơ chế LIFO.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing ánh xạ khóa và shard tới bất kỳ NodeId nào.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId và ShardId sử dụng mã hóa/giải mã icode, không phụ thuộc serde.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Mô tả giao diện

- `hash64`: Hàm băm 64-bit có hạt giống, xác định, hoạt động đa nền tảng.
- `jump_hash` và `bucket_in`: Các hàm phân bucket JumpHash không trạng thái.
- `MementoHash`: Công cụ băm hỗ trợ thêm/xóa bất kỳ slot nào, đồng thời duy trì tính đơn điệu và mức di trú tối thiểu.
- `NodeRing`: Vòng định tuyến phân tán dành cho bất kỳ `NodeId` và `ShardId` nào.
- `NodeId` và `ShardId`: Các kiểu định danh nút và shard triển khai `icode::Encode` và `icode::Decode`.
- `Error` và `Result`: Bao gồm các trạng thái lỗi như vòng rỗng, số bucket không hợp lệ, nút trùng lặp và tràn chỉ số.

## Phụ thuộc

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
