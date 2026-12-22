# quepaxa_io

IO 드라이버가 없는 QuePaxa 증인 그룹 단일 라운드 합의 엔진.

이벤트 입력과 액션 출력을 통해 네트워크와 스토리지 계층을 분리하고, 우선순위 마스터 노드가 충돌이 없을 경우 단일 라운드에서 슬롯을 커밋하며, 노드 경쟁 또는 파티션 복구 시 다중 라운드 무작위 우선순위 수렴으로 자동 전환하고, 하트비트 추격 및 스냅샷 압축 설치를 지원합니다.

## 사용 예시

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // 증인 그룹 각 노드에 대한 복제본 상태 머신을 초기화합니다.
  for &id in &member_li {
    let cfg = ConsensusCfg {
      self_id: id,
      member_li: member_li.clone(),
      retransmit_tick: 2,
      heartbeat_tick: 4,
      max_payload_byte: 4096,
    };
    replica_map.insert(id, Replica::new(cfg)?);
  }

  let leader = NodeId(1);
  let mut queue: VecDeque<Envelope> = VecDeque::new();
  let mut commit_li: Vec<(NodeId, Slot, Vec<u8>)> = Vec::new();

  // 우선순위 마스터 노드가 단일 라운드 빠른 경로를 통해 두 개의 명령을 연속 커밋합니다.
  for cmd in [b"set:alpha=1".as_slice(), b"set:beta=2".as_slice()] {
    if let Some(rep) = replica_map.get_mut(&leader) {
      for act in rep.step(Input::Propose {
        payload: cmd.to_vec(),
      })? {
        match act {
          Action::Send(env) => queue.push_back(env),
          Action::Commit { slot, payload, .. } => commit_li.push((leader, slot, payload)),
          Action::NeedSnapshot { .. } => {}
        }
      }
    }

    while let Some(env) = queue.pop_front() {
      let target = env.to;
      if let Some(rep) = replica_map.get_mut(&target) {
        for act in rep.step(Input::Msg(env))? {
          match act {
            Action::Send(next) => queue.push_back(next),
            Action::Commit { slot, payload, .. } => commit_li.push((target, slot, payload)),
            Action::NeedSnapshot { .. } => {}
          }
        }
      }
    }
  }

  // 커밋된 슬롯의 압축 스냅샷을 생성하고 이전 로그를 정리합니다.
  if let Some(rep) = replica_map.get_mut(&leader) {
    let snap = rep.compact_through(Slot(1), b"state-v2".to_vec())?;
    println!(
      "leader fast_path={} committed={:?} snap_through={:?} total_commit={}",
      rep.fast_path_count(),
      rep.committed_slot(),
      snap.through_slot,
      commit_li.len()
    );
  }

  Ok(())
}
```

## 인터페이스 설명

- `Replica`: IO가 없는 증인 그룹 복제본 상태 머신으로, `step`을 통해 `Input`을 처리하고 `Action` 목록을 반환하며, `compact_through`를 통해 커밋된 슬롯을 절단합니다.
- `ConsensusCfg` 및 `Snapshot`: 증인 그룹 구성 매개변수 및 뒤처진 노드 추격을 위한 스냅샷 설명 구조.
- `Input` 및 `Action`: 외부 입력 이벤트(네트워크 엔벨로프, 로직 클럭 틱, 로컬 제안, 스냅샷 설치) 및 실행할 부수 효과(패킷 전송, 순서대로 커밋, 스냅샷 요청).
- `Envelope` 및 `Msg`: 노드 간 교환되는 기록 요청, 기록 응답, 결정 알림, 추격 및 하트비트 메시지.
- `SlotProposer`, `Register` 및 `Summary`: 단일 슬롯 제안 상태 머신 및 구간 요약 기록기 구현.
- `Slot`, `Step`, `ValueKey`, `Proposal` 및 `PriorityRng`: 로그 슬롯, 로직 단계 번호, 전역 값 식별자, 우선순위 정렬 제안 및 결정론적 난수 생성기.
- `ConsensusErr` 및 `ConsensusResult`: 구성 검증, 멤버십 집합, 페이로드 상한, 만료 스냅샷 및 미커밋 압축 등 오류 정의.

## 종속성

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
