# hlc_clock

물리적 드리프트 상한 검증을 지원하는 단조 혼합 로직 클록 라이브러리.

단일 코어 내에서 락리스(lock-free) 방식의 엄격하게 단조로운 타임스탬프 생성 및 노드 간 인과 관계 병합 기능을 제공합니다. 시스템의 벽시계가 멈추거나 되감기될 경우 로직 카운터를 통해 부분 순서 증가를 유지하며, 원격지의 물리적 시간이 사전 설정된 드리프트 임계값을 초과하거나 로직 카운터가 오버플로우될 경우 로컬 상태 업데이트를 거부합니다.

## 사용 예시

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // 시뮬레이션 벽시계를 기반으로 혼합 로직 클록을 생성합니다.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // 드리프트 임계값 내의 원격 타임스탬프를 병합하고, 로직 카운터를 증가시켜 원격지를 초과합니다.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // 최대 드리프트 임계값을 초과하는 원격 타임스탬프는 거부하고 로컬 상태는 변경되지 않습니다.
  let too_far = HlcTs::new(2_000, 0);
  if let Err(HlcErr::ClockDriftExceeded {
    remote_ms,
    local_ms,
    max_drift_ms,
  }) = clock.observe(too_far)
  {
    println!(
      "drift rejected: remote={remote_ms}ms local={local_ms}ms limit={max_drift_ms}ms last={:?}",
      clock.last()
    );
  }

  // 시스템 벽시계를 기반으로 클록을 생성하고 하위 HlcTs를 진행시킵니다.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## 인터페이스 설명

- `HlcTs`: 물리적 밀리초와 로직 카운터로 구성된 혼합 로직 타임스탬프로, `tick`과 `merge`를 지원합니다.
- `WallClock`: Unix 에포크 밀리초 기반 벽시계 소스 특성으로, 내장된 시스템 벽시계 `SysWallClock`과 테스트용 `MockWallClock`을 제공합니다.
- `HlcClock`: `max_drift_ms` 드리프트 검증을 지원하는 단일 코어 혼합 로직 클록으로, `system`, `new`, `now`, `observe`, `last` 및 `max_drift_ms`를 제공합니다.
- `DEFAULT_MAX_DRIFT_MS`: 노드 간 물리적 클록 드리프트가 허용되는 기본 최대 밀리초 값.
- `HlcErr` 및 `HlcResult`: 드리프트 임계값 초과, 로직 카운터 오버플로우, 잘못된 드리프트 임계값 등의 오류 유형을 포함합니다.

## 의존성

- [thiserror](https://crates.io/crates/thiserror)
