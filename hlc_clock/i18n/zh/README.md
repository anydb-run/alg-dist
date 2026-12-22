# hlc_clock

具备物理漂移上界校验的单调混合逻辑时钟库。

在单核内提供无锁、严格单调的时间戳生成与跨节点因果合并能力。当系统墙钟停滞或回拨时依靠逻辑计数器维持偏序递增，并在远端物理时间超出预设漂移阈值或逻辑计数器溢出时拒绝更新本地状态。

## 使用示例

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // 创建基于模拟墙钟的混合逻辑时钟。
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // 合并漂移阈值内的远端时间戳，逻辑计数器推进超越远端。
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // 拒绝超出最大漂移阈值的远端时间戳，且本地状态保持不变。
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

  // 创建基于系统墙钟的时钟并推进底层 HlcTs。
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms)?;
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## 接口说明

- `HlcTs`：由物理毫秒与逻辑计数器构成的混合逻辑时间戳，支持 `tick` 与 `merge`。
- `WallClock`：Unix 纪元毫秒墙钟来源特征，内置系统墙钟 `SysWallClock` 与测试用 `MockWallClock`。
- `HlcClock`：带 `max_drift_ms` 漂移校验的单核混合逻辑时钟，提供 `system`、`new`、`now`、`observe`、`last` 与 `max_drift_ms`。
- `DEFAULT_MAX_DRIFT_MS`：默认允许的最大节点间物理时钟漂移毫秒数。
- `HlcErr` 与 `HlcResult`：覆盖漂移超限、逻辑计数器溢出与非法漂移阈值等错误类型。

## 依赖

- [thiserror](https://crates.io/crates/thiserror)
