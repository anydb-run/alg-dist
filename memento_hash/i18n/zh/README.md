# memento_hash

支持最小迁移与后进先出槽位恢复的 MementoHash 一致性哈希与节点路由环。

基于 JumpHash 扩展出轻量替换记录表，任意节点上下线时仅受影响槽位的数据发生迁移，无需虚拟节点环与大内存占用。标识类型原生支持 `icode` 二进制编解码，不依赖 `serde`。

## 使用示例

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // 直接用 JumpHash 映射到 64 个桶。
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash 支持任意桶摘除与后进先出恢复。
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing 将键和分片映射到任意 NodeId。
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId 与 ShardId 使用 icode 编解码，无 serde 依赖。
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## 接口说明

- `hash64`：跨平台确定性 64 位带种子哈希函数。
- `jump_hash` 与 `bucket_in`：无状态 JumpHash 分桶函数。
- `MementoHash`：支持增删任意槽位且保持单调性与最小迁移的哈希引擎。
- `NodeRing`：面向任意 `NodeId` 与 `ShardId` 的分布式路由环。
- `NodeId` 与 `ShardId`：实现 `icode::Encode` 与 `icode::Decode` 的节点和分片标识类型。
- `Error` 与 `Result`：覆盖空环、非法桶数、重复节点与索引溢出等错误状态。

## 依赖

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
