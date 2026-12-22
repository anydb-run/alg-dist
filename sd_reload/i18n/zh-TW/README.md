# sd_reload

以純 Rust 實作的 systemd 通知、套接字啟動、訊號擷取、優雅排空與原地熱替換函式庫。

零 `libsystemd` C 依賴，支援 `Type=notify` 與 `ExecReload=kill -HUP $MAINPID` 維運模式，讓服務在 `/opt/bin` 以原子方式替換二進位後，能在不遺失 `$MAINPID` 的前提下安全排空進行中的請求，並原地切換至新映像。

## 功能

- 跨平台抽象特徵：`GracefulReload` 統一封裝訊號、狀態通知、監聽描述符與原地熱替換；Linux 使用 `LinuxReload`，其他平台預設使用 `WarnReload` 輸出警告並跳過，後續可依需接入新實作。
- 純 Rust `sd_notify`：支援一般路徑與 Linux 抽象套接字（`@` 字首），未設定 `NOTIFY_SOCKET` 時靜默回傳 `Ok(false)`。
- 完整的狀態通知：提供 `notify_ready`、`notify_reloading`（含 `MONOTONIC_USEC`）、`notify_stopping`、`notify_status` 與 `notify_watchdog`。
- 套接字啟動解析：驗證 `LISTEN_PID`，並解析 `LISTEN_FDS` 與 `LISTEN_FDNAMES`。
- 異步訊號安全擷取：擷取 `SIGHUP`（重新載入）與 `SIGTERM`/`SIGINT`（關閉），關閉優先級高於重新載入。
- 優雅排空閘控：`DrainGate` 會拒絕排空後的新任務，並等待所有 `DrainGuard` 釋放或回傳超時；提供 `reload_with_drain` 與 `shutdown_with_drain` 協調方法。
- 原地熱替換：`reexec` 在 Unix 上透過 `execve` 原地載入新二進位並保留程序 PID，失敗時自動恢復閘控並回報就緒。

## 介面

- `GracefulReload`、`LinuxReload`（僅 Linux）、`WarnReload`、`PlatformReload`、`platform()`：跨平台優雅重啟特徵與預設實例。
- `notify_raw(state)`、`notify_ready()`、`notify_reloading()`、`notify_stopping()`、`notify_status(text)`、`notify_watchdog()`：傳送 systemd 通知訊息。
- `listen_fd_li()`、`parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`：解析繼承的監聽描述符。
- `install()`、`poll()`、`take()`、`clear()`：註冊與消費 `Signal::Reload` / `Signal::Shutdown`。
- `DrainGate`、`DrainGuard`：控制新任務准入與排空等待。
- `reexec(bin_path, arg_li)`：驗證目標檔案存在後，原地執行新二進位。

## 使用範例

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // 取得目前平台的優雅重啟實作（Linux 啟用 systemd，其他平台以警告方式回退）
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // 根據訊號執行優雅重新載入或關閉排空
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
