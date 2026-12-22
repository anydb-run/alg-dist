# sd_reload

纯 Rust 实现的 systemd 通知、套接字激活、信号捕获、优雅排空与原地热替换库。

零 `libsystemd` C 依赖，适配 `Type=notify` 与 `ExecReload=kill -HUP $MAINPID` 运维模式，使服务在 `/opt/bin` 原子替换二进制后可在不丢失 `$MAINPID` 的前提下安全排空在途请求并原地切换新映像。

## 特性

- 跨平台抽象特征：`GracefulReload` 统一封装信号、状态通知、监听描述符与原地热替换；Linux 使用 `LinuxReload`，其他平台默认使用 `WarnReload` 输出告警并跳过，后续可按需接入新实现。
- 纯 Rust `sd_notify`：支持普通路径与 Linux 抽象套接字（`@` 前缀），未设置 `NOTIFY_SOCKET` 时安静返回 `Ok(false)`。
- 完整状态通知：提供 `notify_ready`、`notify_reloading`（含 `MONOTONIC_USEC`）、`notify_stopping`、`notify_status` 与 `notify_watchdog`。
- 套接字激活解析：校验 `LISTEN_PID` 并解析 `LISTEN_FDS` 与 `LISTEN_FDNAMES`。
- 异步信号安全捕获：捕获 `SIGHUP`（重加载）与 `SIGTERM`/`SIGINT`（停机），关机优先级高于重加载。
- 优雅排空门控：`DrainGate` 基于单核 `!Send` 的 `Rc` 与 `Cell` 拒绝排空后的新任务，提供零锁异步 `drained()` 通知与非阻塞 `try_drained()` 检查；提供 `reload_with_drain` 与 `shutdown_with_drain` 编排方法，且 `prepare` 或 `reexec` 失败时取消排空并严禁误报就绪。
- 原地热替换：`reexec` 在 Unix 上通过 `execve` 原地加载新二进制并保留进程 PID，失败时自动恢复门控并上报就绪。

## 接口

- `GracefulReload`、`LinuxReload`（仅 Linux）、`WarnReload`、`PlatformReload`、`platform()`：跨平台优雅重启特征与默认实例。
- `notify_raw(state)`、`notify_ready()`、`notify_reloading()`、`notify_stopping()`、`notify_status(text)`、`notify_watchdog()`：发送 systemd 通知报文。
- `listen_fd_li()`、`parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`：解析继承的监听描述符。
- `install()`、`poll()`、`take()`、`clear()`：注册与消费 `Signal::Reload` / `Signal::Shutdown`。
- `DrainGate`、`DrainGuard`、`DrainFut`：单核 `!Send` 零锁新任务准入与异步排空等待。
- `reexec(bin_path, arg_li)`：校验目标文件存在后原地执行新二进制。

## 使用演示

```rust
use std::path::Path;

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // 获取当前平台的优雅重启实现（Linux 启用 systemd，其余平台告警回退）
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // 按信号执行优雅重加载或停机排空
  if let Some(sig) = reload.take_signal() {
    match sig {
      Signal::Reload => {
        let _ = reload.reload_with_drain(&gate, Path::new("/opt/bin/app"), &[], || Ok(()));
      }
      Signal::Shutdown => {
        reload.shutdown_with_drain(&gate)?;
      }
    }
  }
  Ok(())
}
```
