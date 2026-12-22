# memento_hash

最小移行とLIFOスロット復元をサポートするMementoHashコンシステントハッシュとノードルーティングリング。

JumpHashを拡張した軽量な置換記録テーブルを基盤とし、任意のノードがオンライン/オフラインになっても影響を受けるスロットのデータのみが移行され、仮想ノードリングや大規模なメモリ使用は不要です。識別タイプは`icode`のバイナリエンコード/デコードをネイティブでサポートし、`serde`に依存しません。

## 使用例

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // JumpHashを直接使用して64個のバケットにマッピングします。
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHashは任意のバケットの削除とLIFO復元をサポートします。
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRingはキーとシャードを任意のNodeIdにマッピングします。
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeIdとShardIdはicodeでエンコード/デコードされ、serdeへの依存はありません。
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## インターフェース説明

- `hash64`：クロスプラットフォームで決定論的な64ビットシード付きハッシュ関数。
- `jump_hash`と`bucket_in`：ステートレスなJumpHashバケット分割関数。
- `MementoHash`：任意のスロットの追加・削除に対応し、単調性と最小移行を維持するハッシュエンジン。
- `NodeRing`：任意の`NodeId`と`ShardId`を対象とした分散ルーティングリング。
- `NodeId`と`ShardId`：`icode::Encode`と`icode::Decode`を実装したノードおよびシャードの識別タイプ。
- `Error`と`Result`：空のリング、不正なバケット数、重複ノード、インデックスオーバーフローなどのエラー状態を網羅。

## 依存関係

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
