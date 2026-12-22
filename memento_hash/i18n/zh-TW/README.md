# memento_hash

支援最小遷移與後進先出槽位恢復的 MementoHash 一致性雜湊與節點路由環。

基於 JumpHash 擴展出輕量替換記錄表，任意節點上下線時僅受影響槽位的資料發生遷移，無需虛擬節點環與大量記憶體佔用。識別類型原生支援 `icode` 二進位編解碼，不依賴 `serde`。

## 使用範例

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // 直接使用 JumpHash 映射到 64 個儲存桶。
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash 支援任意儲存桶移除與後進先出恢復。
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing 將鍵與分片映射到任意 NodeId。
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId 與 ShardId 使用 icode 編解碼，無 serde 依賴。
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## 介面說明

- `hash64`：跨平台確定性 64 位帶種子雜湊函數。
- `jump_hash` 與 `bucket_in`：無狀態 JumpHash 分桶函數。
- `MementoHash`：支援新增與刪除任意槽位，同時保持單調性與最小遷移的雜湊引擎。
- `NodeRing`：針對任意 `NodeId` 與 `ShardId` 的分散式路由環。
- `NodeId` 與 `ShardId`：實作 `icode::Encode` 與 `icode::Decode` 的節點與分片識別類型。
- `Error` 與 `Result`：涵蓋空環、非法儲存桶數量、重複節點與索引溢位等錯誤狀態。

## 依賴

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
