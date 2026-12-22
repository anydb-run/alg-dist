# auto_conc

다중 인터페이스, 다중 토큰의 병렬 호출을 위한 적응형 병렬 스케줄러로, [hio](https://docs.rs/hio) 싱글코어 비동기 런타임에서 동작합니다.

상류 서비스의 실제 레이트 제한 임계값은 시간과 키 할당량에 따라 동적으로 변동하므로 고정 병렬 수로는 처리량이 낭비되거나 반복적으로 레이트 제한이 발생하기 쉽습니다。

`auto_conc`는 각 슬롯에서 독립적으로 `1`부터 병렬 상한을 탐색하며, 첫 글자 지연 추세와 응답 결과에 따라 윈도우를 부드럽게 조정하고, 레이트 제한 또는 영구 장애 발생 시 슬롯을 전환 및 격리합니다。

## 사용법

Linux에서는 `hio/uring`이 기본적으로 활성화됩니다. 애플리케이션에서 `hio/epoll`도 동시에 활성화한 경우, 커널 또는 컨테이너에서 `io_uring`이 비활성화되면 런타임이 자동으로 `epoll`로 폴백됩니다. `epoll`만 사용하려면 애플리케이션에서 이 라이브러리와 `hio`의 기본 기능을 비활성화하고 `hio/epoll`을 활성화해야 합니다.

```rust
//! 적응형 단일 슬롯 스케줄링 데모: 리스 획득, 첫 바이트 소요 시간 보고, 레이트 제한 쿨다운 처리 및 스냅샷 읽기
//!
//! cargo run -p auto_conc --example sim

use std::{num::NonZeroU16, time::Duration};

use auto_conc::{Acquire, Cfg, Hub, Outcome, Prio, SlotSet};

#[hio::main]
async fn main() {
  let hub = Hub::with_cfg(
    2,
    Cfg {
      max_conc: NonZeroU16::new(64).unwrap(),
      ..Cfg::default()
    },
  );
  let mut avoid = SlotSet::new(2);

  // New 우선순위로 첫 번째 사용 가능한 슬롯 요청
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // 유효 응답 데이터가 최초로 수신되면 즉시 TTFB를 보고
    lease.on_first_byte(Duration::from_millis(120));
    // 해당 슬롯에서 429 레이트 제한 발생 및 쿨다운 권장 시간 시뮬레이션
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // 재시도 시 쿨다운 상태의 슬롯을 건너뛰고 다른 건강한 슬롯으로 즉시 스케줄링
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::Retry, &avoid).await {
    let slot = lease.slot();
    lease.on_first_byte(Duration::from_millis(90));
    lease.settle(Outcome::Ok { tok: 420 });
    println!("retry succeeded on slot {slot}");
  }

  let snap = hub.snap();
  println!("peak={} cap={} tok={}", snap.peak, snap.cap, snap.tok);
}
```

실행 예제:

```bash
cargo run -p auto_conc --example sim
```

## 인터페이스

### Hub

멀티 슬롯 적응형 병렬 스케줄링 센터입니다。

- `Hub::new(slot_cnt, max_conc)`: 기본 매개변수, 지정된 슬롯 수 및 전역 병렬 상한으로 스케줄러를 생성
- `Hub::with_cfg(slot_cnt, cfg)`: 사용자 지정 `Cfg`로 스케줄러를 생성
- `acquire(prio, avoid)`: 우선순위에 따라 사용 가능한 슬롯 리스를 신청하고 `avoid`의 슬롯을 건너뛰어 `Acquire`를 반환
- `snap()`: 전역 집계 스냅샷 `HubSnap` 반환(현재 병렬 수, 진행 중 스트림 수, 현재 윈도우 및 `cap`, 역사적 피크, 대기열 수, 생존 슬롯 수, 누적 토큰 수)
- `slot_snap(slot)`: 지정된 슬롯의 `SlotSnap` 스냅샷 반환

### Cfg와 DEFAULT_MAX

스케줄러 파라미터 설정:

- `DEFAULT_MAX`: 기본 전역 병렬 상한 `4096`(단일 슬롯은 여전히 `1`부터 탐색 시작)
- `max_conc`: 전역 병렬 총 상한
- `probe_step`: 데이터 확인 및 건강 상태일 때의 최소 윈도우 확장 간격(기본값 `1s`, `0`으로 설정하면 TTFB 도달 주기에 따라만 윈도우 확장)
- `base_cool` / `max_cool`: 레이트 제한 쿨다운 기본 및 상한 시간(기본값 `1s` ~ `30s`)
- `pace_gap`: 동일 슬롯 연속 발송의 최소 간격(기본값 `25ms`)

### Acquire와 Lease

- `Acquire::Lease(lease)`: 획득한 슬롯 리스. `slot()`은 슬롯 인덱스를 반환하고, `on_first_byte(ttft)`은 첫 응답 데이터 수신 시 지연 기준선을 갱신하고 쿼스트스타트 확장을 해제하며, `settle(outcome)`은 현재 요청을 정산하고 쿨다운 제안을 반환
- `Acquire::Exhausted`: 생존 슬롯이 존재하나 전부 `avoid`에 포함됨
- `Acquire::AllDead`: 모든 슬롯이 영구 정지됨(또는 슬롯 수가 `0`)

`Lease`가 `settle` 호출 전에 폐기되면 자동으로 `Outcome::Abort`로 할당량을 반환합니다。

### Outcome

요청 정산 피드백:

- `Outcome::Ok { tok }`: 요청 성공 및 누적 토큰 수
- `Outcome::Congest { severity, retry_after, tok }`: 레이트 제한, 과부하 또는 네트워크 변동으로 윈도우 롤백 및 쿨다운 트리거
- `Outcome::Abort`: 로컬 취소 또는 비혼잡 실패. 슬롯만 반환하고 윈도우를 축소하지 않음
- `Outcome::Dead { code }`: 인증 또는 할당량 영구 만료(HTTP 401–403 등), 해당 슬롯을 영구 격리

### Prio, Phase와 SlotSet

- `Prio`: 요청 큐의 3단계 엄격 우선순위, `Retry`(재시도), `Cont`(다중 라운드 계속), `New`(새 작업) 순서
- `Phase`:슬롯 혼잡 단계로, `Idle`, `Fast`(빠른 시작), `Probe`, `Cruise`, `Cool`, `Recover` 및 `Dead`를 포함한다
- `SlotSet`: 단일 요청에서 시도한 슬롯을 기록하는 컴팩트 비트맵, `<= 64`개 슬롯은 전량 인라인으로 힙 할당 없음

## 메커니즘

- 데이터 기반 쿼스트스타트: 각 슬롯은 `Idle` 상태에서 첫 요청을 발송한 후 `Fast` 단계로 전환되며, `1`에서 시작하고 동시에 유효 데이터가 아직 수신되지 않은 인플라이트 요청은 최대 `1`개만 유지. 첫 응답 데이터를 수신하고 이전 확장 이후 `probe_step`(기본 `1`초, `0`으로 설정 가능) 이상이 경과해야 `1`을 증가시켜 다음 동시 요청을 허용하며, 최초 혼잡 또는 오류가 발생할 때까지 진행
- 인-플라이 앵커링 백오프: `Fast` 단계에서 일시적 오류가 발생하거나 이후 혼잡이 감지되면 즉시 쿼스트스타트를 중단하고 백오프. 동일 세대 동시 오류에는 윈도우를 한 번만 감수하고, 하한을 첫 응답 데이터를 수신한 인-플라이 요청 수에 앵커링하여 연쇄적 아발란치 윈도우 수축을 방지
- 단일 프로브 복구: 쿨다운 종료 후 `Recover` 단계로 진입하여 확인되지 않은 요청 `1`개만 통과시켜 업스트림 회복을 검증하고, 첫 응답 데이터를 수신한 뒤 `Cruise`로 전환하여 전체 윈도우를 해제
- 3단계 O(1) 큐 및 단일 타이머: 슬롯 slab과 단일 타이밍 워커를 사용하여 태스크 취소나 타임아웃으로 Future가 폐기될 때 O(1) 제거를 수행하고 백그라운드 리크 없음
