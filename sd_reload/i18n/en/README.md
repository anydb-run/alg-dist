# sd_reload

A pure Rust library for systemd notification, socket activation, signal catching, graceful draining, and in-place hot replacement.

Zero `libsystemd` C dependency. Designed for `Type=notify` and `ExecReload=kill -HUP $MAINPID` operations patterns, allowing a service to safely drain in-flight requests and switch to a new image in place after atomically replacing the binary under `/opt/bin`, without losing `$MAINPID`.

## Features

- Cross-platform abstraction trait: `GracefulReload` uniformly encapsulates signals, state notifications, listener descriptors, and in-place hot replacement; Linux uses `LinuxReload`, other platforms default to `WarnReload` which emits a warning and skips, with new implementations pluggable on demand.
- Pure Rust `sd_notify`: supports both regular paths and Linux abstract sockets (`@` prefix); silently returns `Ok(false)` when `NOTIFY_SOCKET` is not set.
- Full state notifications: provides `notify_ready`, `notify_reloading` (with `MONOTONIC_USEC`), `notify_stopping`, `notify_status`, and `notify_watchdog`.
- Socket activation parsing: validates `LISTEN_PID` and parses `LISTEN_FDS` and `LISTEN_FDNAMES`.
- Async signal-safe catching: handles `SIGHUP` (reload) and `SIGTERM`/`SIGINT` (shutdown); shutdown takes priority over reload.
- Graceful drain gate: `DrainGate` builds on single-core `!Send` `Rc` and `Cell` to reject new tasks after draining, provides zero-lock asynchronous `drained()` notification and non-blocking `try_drained()` checks, and offers `reload_with_drain` and `shutdown_with_drain` orchestration methods, cancelling the drain on `prepare` or `reexec` failure while strictly forbidding false readiness reports.
- In-place hot replacement: `reexec` on Unix uses `execve` to load the new binary in place while preserving the process PID; on failure, automatically restores the gate and reports readiness.

## API

- `GracefulReload`, `LinuxReload` (Linux only), `WarnReload`, `PlatformReload`, `platform()`: cross-platform graceful restart trait and default instances.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: send systemd notification messages.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: parse inherited listen file descriptors.
- `install()`, `poll()`, `take()`, `clear()`: register and consume `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard`, `DrainFut`: single-core `!Send` zero-lock admission of new tasks and asynchronous drain waiting.
- `reexec(bin_path, arg_li)`: verify the target file exists, then execute the new binary in place.

## Usage Example

```rust
use std::path::Path;

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Get the graceful restart implementation for the current platform (Linux enables systemd; other platforms fall back with a warning)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Perform a graceful reload or shutdown drain based on the received signal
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
