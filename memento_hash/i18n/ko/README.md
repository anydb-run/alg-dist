# memento_hash

MementoHash 일관성 해싱 및 노드 라우팅 링으로, 최소 마이그레이션과 후입선출 슬롯 복구를 지원합니다.

JumpHash를 기반으로 경량 교체 기록 테이블을 확장하여, 임의의 노드가 온라인/오프라인 상태가 변경될 때 영향을 받는 슬롯의 데이터만 마이그레이션하므로 가상 노드 링과 대용량 메모리 점유가 필요하지 않습니다. 식별자 타입은 `serde`에 의존하지 않고 `icode` 바이너리 인코딩/디코딩을 기본으로 지원합니다.

## 사용 예시

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // JumpHash를 직접 사용하여 64개의 버킷에 매핑합니다.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash는 임의의 버킷 제거와 후입선출 복구를 지원합니다.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing은 키와 샤드를 임의의 NodeId에 매핑합니다.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId와 ShardId는 icode로 인코딩/디코딩되며 serde 의존성이 없습니다.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## 인터페이스 설명

- `hash64`: 크로스 플랫폼 결정론적 64비트 시드 기반 해시 함수.
- `jump_hash`와 `bucket_in`: 상태 없는 JumpHash 버킷 분할 함수.
- `MementoHash`: 임의의 슬롯 추가/제거를 지원하며 단조성과 최소 마이그레이션을 유지하는 해시 엔진.
- `NodeRing`: 임의의 `NodeId`와 `ShardId`를 대상으로 하는 분산 라우팅 링.
- `NodeId`와 `ShardId`: `icode::Encode`와 `icode::Decode`를 구현한 노드 및 샤드 식별자 타입.
- `Error`와 `Result`: 빈 링, 잘못된 버킷 수, 중복 노드, 인덱스 오버플로우 등의 오류 상태를 포괄합니다.

## 의존성

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
