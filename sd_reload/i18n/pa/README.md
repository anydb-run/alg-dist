# sd_reload

ਸ਼ੁੱਧ Rust ਵਿੱਚ ਲਾਗੂ systemd ਨੋਟੀਫਿਕੇਸ਼ਨ, ਸਾਕੇਟ ਐਕਟੀਵੇਸ਼ਨ, ਸਿਗਨਲ ਕੈਪਚਰ, ਸੁਚਾਰੂ ਡ੍ਰੇਨਿੰਗ ਅਤੇ ਓਨ-ਸਾਈਟ ਹੌਟ-ਰੀਪਲੇਸਮੈਂਟ ਲਾਇਬ੍ਰੇਰੀ।

`libsystemd` C ਨਿਰਭਰਤਾ ਤੋਂ ਪੂਰੀ ਤਰ੍ਹਾਂ ਮੁਕਤ, `Type=notify` ਅਤੇ `ExecReload=kill -HUP $MAINPID` ਓਪਰੇਸ਼ਨਲ ਮੋਡ ਨਾਲ ਅਨੁਕੂਲ; ਇਹ ਸੇਵਾ ਨੂੰ `/opt/bin` ਵਿੱਚ ਬਾਈਨਰੀ ਨੂੰ ਐਟੌਮਿਕ ਢੰਗ ਨਾਲ ਬਦਲਣ ਤੋਂ ਬਾਅਦ `$MAINPID` ਗੁਆਏ ਬਿਨਾਂ ਲੰਘ ਰਹੇ ਰਿਕਵੇਸ਼ਟਾਂ ਨੂੰ ਸੁਰੱਖਿਅਤ ਢੰਗ ਨਾਲ ਡ੍ਰੇਨ ਕਰਕੇ ਨਵੀਂ ਇਮੇਜ ਵਿੱਚ ਓਨ-ਸਾਈਟ ਸਵਿੱਚ ਕਰਨ ਦੇ ਯੋਗ ਬਣਾਉਂਦੀ ਹੈ।

## ਵਿਸ਼ੇਸ਼ਤਾਵਾਂ

- ਕਰਾਸ-ਪਲੇਟਫਾਰਮ ਐਬਸਟ੍ਰੈਕਸ਼ਨ ਵਿਸ਼ੇਸ਼ਤਾ: `GracefulReload` ਸਿਗਨਲਾਂ, ਸਟੇਟਸ ਨੋਟੀਫਿਕੇਸ਼ਨਾਂ, ਲਿਸਨਿੰਗ ਡਿਸਕ੍ਰਿਪਟਰਾਂ ਅਤੇ ਓਨ-ਸਾਈਟ ਹੌਟ-ਰੀਪਲੇਸਮੈਂਟ ਨੂੰ ਇਕਸਾਰ ਢੰਗ ਨਾਲ ਪੈਕੇਜ ਕਰਦੀ ਹੈ; Linux ਉੱਤੇ `LinuxReload` ਦੀ ਵਰਤੋਂ ਹੁੰਦੀ ਹੈ, ਜਦਕਿ ਹੋਰ ਪਲੇਟਫਾਰਮ ਡਿਫਾਲਟ ਤੌਰ 'ਤੇ ਚੇਤਾਵਨੀਆਂ ਜਾਰੀ ਕਰਨ ਲਈ `WarnReload` ਦੀ ਵਰਤੋਂ ਕਰਦੇ ਹਨ ਅਤੇ ਇਸ ਨੂੰ ਸਕਿਪ ਕਰਦੇ ਹਨ; ਭਵਿੱਖ ਵਿੱਚ ਲੋੜ ਅਨੁਸਾਰ ਨਵੇਂ ਕਾਰਨਾਮੇ ਜੋੜੇ ਜਾ ਸਕਦੇ ਹਨ।
- ਸ਼ੁੱਧ Rust `sd_notify`: ਆਮ ਪਾਥਾਂ ਅਤੇ Linux ਐਬਸਟ੍ਰੈਕਟ ਸਾਕੇਟਾਂ (`@` ਪ੍ਰੀਫਿਕਸ) ਦੋਵਾਂ ਨੂੰ ਸਪੋਰਟ ਕਰਦਾ ਹੈ; ਜੇ `NOTIFY_SOCKET` ਸੈੱਟ ਨਹੀਂ ਹੈ, ਤਾਂ ਚੁੱਪਚਾਪ `Ok(false)` ਵਾਪਸ ਕਰਦਾ ਹੈ।
- ਪੂਰਨ ਸਟੇਟਸ ਨੋਟੀਫਿਕੇਸ਼ਨ: `notify_ready`, `notify_reloading` (`MONOTONIC_USEC` ਸਮੇਤ), `notify_stopping`, `notify_status` ਅਤੇ `notify_watchdog` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ।
- ਸਾਕੇਟ ਐਕਟੀਵੇਸ਼ਨ ਪਾਰਸਿੰਗ: `LISTEN_PID` ਦੀ ਜਾਂਚ ਕਰਦਾ ਅਤੇ `LISTEN_FDS` ਤੇ `LISTEN_FDNAMES` ਨੂੰ ਪਾਰਸ ਕਰਦਾ ਹੈ।
- ਐਸਿੰਕਰਨਸ ਸਿਗਨਲ-ਸੁਰੱਖਿਅਤ ਕੈਪਚਰ: `SIGHUP` (ਰੀਲੋਡ) ਅਤੇ `SIGTERM`/`SIGINT` (ਸ਼ਟਡਾਊਨ) ਕੈਪਚਰ ਕਰਦਾ ਹੈ; ਸ਼ਟਡਾਊਨ ਦੀ ਪ੍ਰਾਥਮਿਕਤਾ ਰੀਲੋਡ ਨਾਲੋਂ ਵੱਧ ਹੈ।
- ਸੁਚਾਰੂ ਡ੍ਰੇਨਿੰਗ ਗੇਟ: `DrainGate` ਡ੍ਰੇਨਿੰਗ ਤੋਂ ਬਾਅਦ ਨਵੇਂ ਟਾਸਕਾਂ ਨੂੰ ਰੱਦ ਕਰਦਾ ਹੈ ਅਤੇ ਸਾਰੇ `DrainGuard` ਰਿਲੀਜ਼ ਹੋਣ ਜਾਂ ਟਾਈਮਆਊਟ ਵਾਪਸ ਆਉਣ ਤੱਕ ਉਡੀਕ ਕਰਦਾ ਹੈ; `reload_with_drain` ਅਤੇ `shutdown_with_drain` ਆਰਕੈਸਟ੍ਰੇਸ਼ਨ ਮੈਥਡ ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ।
- ਓਨ-ਸਾਈਟ ਹੌਟ-ਰੀਪਲੇਸਮੈਂਟ: `reexec` Unix ਉੱਤੇ `execve` ਰਾਹੀਂ ਨਵੀਂ ਬਾਈਨਰੀ ਨੂੰ ਓਨ-ਸਾਈਟ ਲੋਡ ਕਰਦਾ ਹੈ ਅਤੇ ਪ੍ਰੋਸੈਸ PID ਨੂੰ ਕਾਇਮ ਰੱਖਦਾ ਹੈ; ਅਸਫਲ ਹੋਣ 'ਤੇ ਗੇਟ ਨੂੰ ਸਵੈਚਾਲਿਤ ਢੰਗ ਨਾਲ ਰਿਕਵਰ ਕਰਦਾ ਅਤੇ ਰੈਡੀ ਨੋਟੀਫਿਕੇਸ਼ਨ ਜਾਰੀ ਕਰਦਾ ਹੈ।

## ਇੰਟਰਫੇਸ

- `GracefulReload`, `LinuxReload` (ਕੇਵਲ Linux), `WarnReload`, `PlatformReload`, `platform()`: ਕਰਾਸ-ਪਲੇਟਫਾਰਮ ਸੁਚਾਰੂ ਰੀਸਟਾਰਟ ਵਿਸ਼ੇਸ਼ਤਾਵਾਂ ਅਤੇ ਡਿਫਾਲਟ ਇੰਸਟੈਂਸ।
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: systemd ਨੋਟੀਫਿਕੇਸ਼ਨ ਸੰਦੇਸ਼ ਭੇਜਦੇ ਹਨ।
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: ਇਨਹੈਰਿਟ ਕੀਤੇ ਲਿਸਨਿੰਗ ਡਿਸਕ੍ਰਿਪਟਰਾਂ ਨੂੰ ਪਾਰਸ ਕਰਦੇ ਹਨ।
- `install()`, `poll()`, `take()`, `clear()`: `Signal::Reload` / `Signal::Shutdown` ਨੂੰ ਰਜਿਸਟਰ ਅਤੇ ਕੰਜ਼ਿਊਮ ਕਰਦੇ ਹਨ।
- `DrainGate`, `DrainGuard`: ਨਵੇਂ ਟਾਸਕਾਂ ਦੀ ਐਂਟਰੀ ਅਤੇ ਡ੍ਰੇਨਿੰਗ ਉਡੀਕ ਨੂੰ ਨਿਯੰਤਰਿਤ ਕਰਦੇ ਹਨ।
- `reexec(bin_path, arg_li)`: ਨਿਸ਼ਾਨਾ ਫਾਈਲ ਦੀ ਮੌਜੂਦਗੀ ਦੀ ਜਾਂਚ ਕਰਨ ਤੋਂ ਬਾਅਦ ਨਵੀਂ ਬਾਈਨਰੀ ਨੂੰ ਓਨ-ਸਾਈਟ ਚਲਾਉਂਦਾ ਹੈ।

## ਵਰਤੋਂ ਦਾ ਉਦਾਹਰਨ

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // ਮੌਜੂਦਾ ਪਲੇਟਫਾਰਮ ਲਈ ਸੁਚਾਰੂ ਰੀਸਟਾਰਟ ਕਾਰਨਾਮਾ ਪ੍ਰਾਪਤ ਕਰੋ (Linux ਉੱਤੇ systemd ਚਾਲੂ, ਬਾਕੀ ਪਲੇਟਫਾਰਮਾਂ 'ਤੇ ਚੇਤਾਵਨੀ ਨਾਲ ਫਾਲਬੈਕ)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // ਸਿਗਨਲ ਅਨੁਸਾਰ ਸੁਚਾਰੂ ਰੀਲੋਡ ਜਾਂ ਸ਼ਟਡਾਊਨ ਡ੍ਰੇਨਿੰਗ ਨਿਫ਼ਰਾਤ ਕਰੋ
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
