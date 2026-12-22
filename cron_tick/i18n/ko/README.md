# cron_tick

Rust만으로 구현한 5필드·6필드 그레고리력 cron 표현식 해독 및 다음 트리거 시각 계산 라이브러리.

정확한 그레고리력 달력 산술 및 비트마스크 검색 기반으로 구현하며, 외부 시간 라이브러리 및 데이터베이스 구성 요소에 의존하지 않습니다. 표준 5필드(분, 시, 일, 월, 주), 6필드(초, 분, 시, 일, 월, 주), 매크로 별칭(`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), 목록, 범위, 스텝, 양·음 시대 오프셋을 지원합니다.

## 사용 예시

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // 5필드 업무일 스케줄 표현식(월요일~금요일 09:30)을 해독합니다.
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC(목요일).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // 초 필드가 포함된 6필드 표현식과 표준 매크로 별칭을 해독합니다.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // 윤년 2월 29일 스케줄은 2024-02-29에서 4년 건너 2028-02-29로 이동합니다.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // 잘못된 표현식과 범위를 벗어난 시대는 구조화된 오류를 반환합니다.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## 인터페이스 설명

- `CronExpr::parse`: 5필드, 6필드 또는 표준 매크로 별칭 cron 표현식을 해독합니다.
- `CronExpr::next_fire_sec`: 기준 Unix 초 단위 타임스탬프와 시대 오프셋(`[-43200, 50400]` 초)을 기준으로 기준 시각보다 엄밀하게 큰 다음 트리거 타임스탬프를 계산합니다.
- `Error` 및 `Result`: 표현식 구문 오류 또는 필드 범위를 벗어난 오류 `InvalidExpr`과 시대 오프셋 범위를 벗어난 오류 `InvalidTz`를 포괄합니다.

## 의존성

- [thiserror](https://crates.io/crates/thiserror)
