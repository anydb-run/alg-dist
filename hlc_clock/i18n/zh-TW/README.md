# hlc_clock

具備物理漂移上界驗證的單調混合邏輯時鐘庫。

在單核內提供無鎖、嚴格單調的時間戳產生與跨節點因果合併能力。當系統牆鐘停滯或回撥時，依靠邏輯計數器維持偏序遞增；並在遠端物理時間超出預設漂移閾值或邏輯計數器溢位時，拒絕更新本地狀態。

## 使用範例

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // 建立基於模擬牆鐘的混合邏輯時鐘。
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // 合併漂移閾值內的遠端時間戳，邏輯計數器推進超越遠端。
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // 拒絕超出最大漂移閾值的遠端時間戳，且本地狀態保持不變。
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

  // 建立基於系統牆鐘的時鐘，並推進底層 HlcTs。
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## 介面說明

- `HlcTs`：由物理毫秒與邏輯計數器構成的混合邏輯時間戳，支援 `tick` 與 `merge`。
- `WallClock`：Unix 紀元毫秒牆鐘來源特徵，內建系統牆鐘 `SysWallClock` 與測試用 `MockWallClock`。
- `HlcClock`：帶有 `max_drift_ms` 漂移校驗的單核混合邏輯時鐘，提供 `system`、`new`、`now`、`observe`、`last` 與 `max_drift_ms`。
- `DEFAULT_MAX_DRIFT_MS`：預設允許的最大節點間物理時鐘漂移毫秒數。
- `HlcErr` 與 `HlcResult`：涵蓋漂移超限、邏輯計數器溢位與非法漂移閾值等錯誤類型。

## 依賴

- [thiserror](https://crates.io/crates/thiserror)
