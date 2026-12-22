# hlc_clock

物理ドリフト上限検証を備えた単調混合論理クロックライブラリ。

シングルコア内でロックフリーかつ厳密に単調なタイムスタンプ生成とノード間因果マージ機能を提供します。システムの壁時計が停止または巻き戻った場合、論理カウンターにより部分順序の増加を維持し、リモートの物理時間が既定のドリフト閾値を超えた場合や論理カウンターがオーバーフローした場合は、ローカル状態の更新を拒否します。

## 使用例

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // 模擬壁時計に基づく混合論理クロックを作成します。
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // ドリフト閾値内のリモートタイムスタンプをマージし、論理カウンターを進めてリモートを超過します。
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // 最大ドリフト閾値を超えるリモートタイムスタンプを拒否し、ローカル状態は変更されません。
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

  // システム壁時計に基づくクロックを作成し、基盤の HlcTs を進めます。
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## インターフェース説明

- `HlcTs`：物理ミリ秒と論理カウンターで構成される混合論理タイムスタンプで、`tick` と `merge` をサポートします。
- `WallClock`：Unix エポックミリ秒の壁時計ソースのトレイトで、システム壁時計 `SysWallClock` とテスト用 `MockWallClock` を組み込み提供します。
- `HlcClock`：`max_drift_ms` ドリフト検証を備えたシングルコア混合論理クロックで、`system`、`new`、`now`、`observe`、`last`、`max_drift_ms` を提供します。
- `DEFAULT_MAX_DRIFT_MS`：ノード間の物理時計ドリフトとしてデフォルトで許容される最大ミリ秒数。
- `HlcErr` と `HlcResult`：ドリフト閾値超過、論理カウンターオーバーフロー、不正なドリフト閾値などのエラータイプをカバーします。

## 依存関係

- [thiserror](https://crates.io/crates/thiserror)
