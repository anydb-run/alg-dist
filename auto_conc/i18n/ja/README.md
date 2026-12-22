# auto_conc

複数のインターフェースと複数のトークンによる並行呼び出しに対応する適応型並行スケジューラーで、[hio](https://docs.rs/hio) のシングルコア非同期ランタイム上で動作します。

アップストリームサービスの実際のレート制限閾値は、時間やキーの割り当てに応じて動的に変化するため、固定の並行数ではスループットを浪費するか、繰り返しレート制限をトリガーしてしまいます。

`auto_conc` は各スロットに対して `1` から並行上限の探査を独立に行い、第一Byteレイテンシの推移と応答結果に基づいてウィンドウを滑らかに調整し、レート制限や恒久的無効化時はスロットの切替と分離を行います。

## 使い方

Linux はデフォルトで `hio/uring` を有効にします。アプリケーションが同時に `hio/epoll` を有効にした後、カーネルまたはコンテナが `io_uring` を無効にした場合、実行時に自動的に `epoll` にフォールバックします。`epoll` のみをを使用する場合、アプリケーションは本ライブラリと `hio` のデフォルト機能を無効にし、`hio/epoll` を有効にする必要があります。

```rust
//! 適応型シングルスロットスケジューリングのデモ：リース取得、第一Byte所要時間の報告、レート制限クールダウンの処理、スナップショットの読み取り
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

  // New 優先度で最初の利用可能スロットを申請
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // 初回の有効応答データ受信時に初バイトまでの所要時間（TTFB）を即座に報告
    lease.on_first_byte(Duration::from_millis(120));
    // 該当スロットが 429 レート制限を発動し、クールダウン推奨時間を取得するシミュレーション
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // 再試行時にクールダウン済みスロットをスキップし、他の健全スロットに即時スケジューリング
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

実行例：

```bash
cargo run -p auto_conc --example sim
```

## インターフェース

### Hub

マルチスロット適応型並行スケジューリングセンター。

- `Hub::new(slot_cnt, max_conc)`：デフォルトパラメータで、指定スロット数とグローバル並行上限によりスケジューラを生成
- `Hub::with_cfg(slot_cnt, cfg)`：カスタム `Cfg` を使用してスケジューラを生成
- `acquire(prio, avoid)`：優先度に基づいて利用可能スロットのリースを申請し、`avoid` 内のスロットをスキップして `Acquire` を返す
- `snap()`：グローバル集計スナップショット `HubSnap` を返す（現在並行数、進行中ストリーム数、現在ウィンドウと `cap`、過去ピーク、待機数、存続スロット数、累計トークン数）
- `slot_snap(slot)`：指定スロットの `SlotSnap` スナップショットを返す

### Cfg と DEFAULT_MAX

スケジューラのパラメータ設定：

- `DEFAULT_MAX`：デフォルトグローバル並行上限 `4096`（単一スロットは依然 `1` から探査開始）
- `max_conc`：グローバル並行総上限
- `probe_step`：データ確認済みかつヘルス状態のときの最小ウィンドウ拡大間隔（デフォルト `1s`、`0` に設定すると初バイト到達のリズムのみでウィンドウ拡大）
- `base_cool` / `max_cool`：レート制限クールダウンの基準値と上限時間（デフォルト `1s`～`30s`）
- `pace_gap`：同一スロットの連続送信間隔の最小値（デフォルト `25ms`）

### Acquire と Lease

- `Acquire::Lease(lease)`：取得したスロットのリース；`slot()` はスロットのインデックスを返す、`on_first_byte(ttft)` は初回の応答データ受信時にレイテンシーベースラインを更新しクイックスタートのウィンドウ拡大を解除、`settle(outcome)` は今回のリクエストを確定しクールダウンの注意を返す
- `Acquire::Exhausted`：存続スロットが残っているが、すべて `avoid` に含まれている
- `Acquire::AllDead`：全スロットが恒久的に無効化済み（またはスロット数が `0`）

`Lease` が `settle` 呼び出し前に破棄された場合、自動的に `Outcome::Abort` としてクォータを返却します。

### Outcome

リクエスト精算フィードバック：

- `Outcome::Ok { tok }`：リクエスト成功、トークン数を累計
- `Outcome::Congest { severity, retry_after, tok }`：レート制限、オーバーロード、またはネットワーク揺らぎ、ウィンドウリトリートとクールダウンをトリガー
- `Outcome::Abort`：ローカルキャンセルまたは非輻輳失敗、スロットの返却のみでウィンドウは縮小しない
- `Outcome::Dead { code }`：認証またはクォータの恒久的無効化（HTTP 401–403 など）、当該スロットを恒久的に分離

### Prio、Phase と SlotSet

- `Prio`：リクエストキューの三段階厳格優先度、`Retry`（リトライ）、`Cont`（複数ラウンドの継続伝送）、`New`（新規タスク）の順
- `Phase`：スロットの輻輳フェーズ。`Idle`、`Fast`（ファストスタート）、`Probe`、`Cruise`、`Cool`、`Recover`、`Dead` を含む
- `SlotSet`：単一リクエストで試行済みのスロットを記録するコンパクトなビットマップ、`<= 64` スロットまで全インライン・ヒープアロケーションなし

## 仕組み

- データ駆動型クイックスタート：各スロットは `Idle` から初リクエストを発行すると `Fast` フェーズへ移行し、`1` から開始、同時に有効データ未受信のインフライトリクエストは最大 `1` 件まで保持；初回の応答データを受信し、かつ前回ウィンドウ拡大から `probe_step`（デフォルト `1` 秒、`0` に設定可能）以上経過した場合に `1` 増やして次の並行リクエストを許可し、初回に輻輳またはエラーが発生するまで
- インフライトアンカー型バックオフ：`Fast` フェーズで一過性エラーが発生した場合、または後に輻輳が発生した場合、いずれも即座にクイックスタートを中止してバックオフ；同一世代の並行エラーはウィンドウを一度のみ減算し、下限は初回の応答データを受信済みのインフライトリクエスト数にアンカーすることで、連鎖的なアバランチによるウィンドウ縮小を回避
- 単発プローブによるリカバリー：クールダウン終了後 `Recover` フェーズへ移行し、未確認リクエストを `1` 件のみ許可してアップストリームの回復を検証、初回の応答データを受信後に `Cruise` へ移行し全ウィンドウを解除
- 三段階 O(1) キューと単一タイマー：スロットスラブと単一定時ウェークャを使用し、タスクキャンセルまたはタイムアウトによる Future 破棄時は O(1) で摘出、バックグラウンドリークなし
