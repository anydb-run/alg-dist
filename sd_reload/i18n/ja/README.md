# sd_reload

Rust のみで実装された、systemd 通知・ソケット起動・シグナルキャプチャ・優雅な排空・インプレース・ホットリプレイスメントに対応したライブラリ。

`libsystemd` への C 依存ゼロ。`Type=notify` および `ExecReload=kill -HUP $MAINPID` の運用モードに対応し、`/opt/bin` でバイナリをアトミックに置き換えた後、`$MAINPID` を失うことなく進行中のリクエストを安全に排空し、新しいイメージへインプレースで切り替えられる。

## 特徴

- クロスプラットフォーム抽象化: `GracefulReload` がシグナル・ステータス通知・リスン記述子・インプレース・ホットリプレイスメントを統一的にカプセル化。Linux では `LinuxReload` を使用し、その他のプラットフォームではデフォルトで `WarnReload` を使用して警告を出力し処理をスキップ。必要に応じて新たな実装を後から接続可能。
- Rust 純正の `sd_notify`: 通常パスと Linux 抽象ソケット（`@` プレフィックス）に対応。`NOTIFY_SOCKET` が設定されていない場合は静かに `Ok(false)` を返す。
- 完全なステータス通知: `notify_ready`、`notify_reloading`（`MONOTONIC_USEC` 付き）、`notify_stopping`、`notify_status`、`notify_watchdog` を提供する。
- ソケット起動の解析: `LISTEN_PID` を検証し、`LISTEN_FDS` と `LISTEN_FDNAMES` を解析する。
- 非同期シグナルの安全キャプチャ: `SIGHUP`（リロード）と `SIGTERM`/`SIGINT`（シャットダウン）をキャプチャ。シャットダウンはリロードよりも優先される。
- 優雅な排空ゲート: `DrainGate` は排空開始後の新規タスクを拒否し、すべての `DrainGuard` が解放されるかタイムアウトするまで待機。`reload_with_drain` と `shutdown_with_drain` のオーケストレーションメソッドを提供する。
- インプレース・ホットリプレイスメント: `reexec` は Unix で `execve` を通じて新しいバイナリをインプレースでロードし、プロセスの PID を保持する。失敗時は自動的にゲートを復旧し、準備完了を報告する。

## インターフェース

- `GracefulReload`、`LinuxReload`（Linux のみ）、`WarnReload`、`PlatformReload`、`platform()`: クロスプラットフォームの優雅な再起動トレイトとデフォルトインスタンス。
- `notify_raw(state)`、`notify_ready()`、`notify_reloading()`、`notify_stopping()`、`notify_status(text)`、`notify_watchdog()`: systemd 通知メッセージを送信する。
- `listen_fd_li()`、`parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: 継承されたリスン記述子を解析する。
- `install()`、`poll()`、`take()`、`clear()`: `Signal::Reload` / `Signal::Shutdown` の登録と消費。
- `DrainGate`、`DrainGuard`: 新規タスクの受付制御と排空待機。
- `reexec(bin_path, arg_li)`: 対象ファイルの存在を確認した後、新しいバイナリをインプレースで実行する。

## 使用例

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // 現在のプラットフォームに合わせた優雅な再起動実装を取得（Linux では systemd を有効化、その他のプラットフォームでは警告にフォールバック）
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // シグナルに応じて優雅なリロードまたはシャットダウン時の排空を実行
  if let Some(sig) = reload.take_signal() {
    match sig {
      Signal::Reload => {
        let _ = reload.reload_with_drain(
          &gate,
          Duration::from_secs(5),
          Path::new("/opt/bin/app"),
          &[],
          || Ok(()),
        );
      }
      Signal::Shutdown => {
        reload.shutdown_with_drain(&gate, Duration::from_secs(5))?;
      }
    }
  }
  Ok(())
}
```
