# sd_reload

ಶುದ್ಧ Rust ಅನುಷ್ಠಾನದ systemd ನೋಟಿಫಿಕೇಶನ್, ಸಾಕೆಟ್ ಆಕ್ಟಿವೇಶನ್, ಸಿಗ್ನಲ್ ಕ್ಯಾಪ್ಚರ್, ಎಲೆಗ್ಯಂಟ್ ಡ್ರೇನಿಂಗ್ ಮತ್ತು ಇನ್-ಪ್ಲೇಸ್ ಹಾಟ್-ರಿಪ್ಲೇಸ್‌ಮೆಂಟ್ ಲೈಬ್ರರಿ.

ಶೂನ್ಯ `libsystemd` C ಅವಲಂಬನೆಗಳು, `Type=notify` ಮತ್ತು `ExecReload=kill -HUP $MAINPID` ನಿರ್ವಹಣಾ ಪ್ಯಾಟರ್ನ್‌ಗಳಿಗೆ ಹೊಂದಿಕೆಯಾಗುತ್ತದೆ. ಇದರಿಂದ `/opt/bin`ನಲ್ಲಿ ಬೈನರಿಯನ್ನು ಪರಮಾಣು ರೀತಿಯಲ್ಲಿ ಬದಲಾಯಿಸಿದ ನಂತರ, `$MAINPID` ಅನ್ನು ಕಳೆದುಕೊಳ್ಳದೆ ನಡೆಯುತ್ತಿರುವ ಅನುರೋಧಗಳನ್ನು ಸುರಕ್ಷಿತವಾಗಿ ಡ್ರೇನ್ ಮಾಡಿ ಇನ್-ಪ್ಲೇಸ್‌ನಲ್ಲಿ ಹೊಸ ಇಮೇಜ್‌ಗೆ ಸ್ವಿಚ್ ಮಾಡಬಹುದು.

## ವೈಶಿಷ್ಟ್ಯಗಳು

- ಕ್ರಾಸ್-ಪ್ಲಾಟ್‌ಫಾರ್ಮ್ ಅಬ್ಸ್ಟ್ರಾಕ್ಷನ್ ವೈಶಿಷ್ಟ್ಯ: `GracefulReload` ಸಿಗ್ನಲ್‌ಗಳು, ಸ್ಥಿತಿ ನೋಟಿಫಿಕೇಶನ್‌ಗಳು, ಲಿಸ್ಟೆನಿಂಗ್ ಡಿಸ್ಕ್ರಿಪ್ಟರ್‌ಗಳು ಮತ್ತು ಇನ್-ಪ್ಲೇಸ್ ಹಾಟ್-ರಿಪ್ಲೇಸ್‌ಮೆಂಟ್ ಅನ್ನು ಏಕೀಕೃತವಾಗಿ ಪ್ಯಾಕೇಜ್ ಮಾಡುತ್ತದೆ; Linuxನಲ್ಲಿ `LinuxReload` ಅನ್ನು ಬಳಸುತ್ತದೆ, ಇತರ ಪ್ಲಾಟ್‌ಫಾರ್ಮ್‌ಗಳಲ್ಲಿ ಡೀಫಾಲ್ಟ್‌ವಾಗಿ `WarnReload` ಎಚ್ಚರಿಕೆಗಳನ್ನು ಪ್ರದರ್ಶಿಸಿ ಹಂತವನ್ನು ಅತಿಕ್ರಮಿಸುತ್ತದೆ; ಮುಂದೆ ಅಗತ್ಯಾನುಸಾರ ಹೊಸ ಅನುಷ್ಠಾನಗಳನ್ನು ಸೇರಿಸಬಹುದು.
- ಶುದ್ಧ Rust `sd_notify`: ಸಾಮಾನ್ಯ ಪಾಥ್‌ಗಳು ಮತ್ತು Linux ಅಬ್ಸ್ಟ್ರಾಕ್ಟ್ ಸಾಕೆಟ್‌ಗಳನ್ನು (`@` ಪ್ರೀಫಿಕ್ಸ್) ಬೆಂಬಲಿಸುತ್ತದೆ; `NOTIFY_SOCKET` ಸೆಟ್ ಆಗಿಲ್ಲದಿದ್ದರೆ ಮೌನವಾಗಿ `Ok(false)` ಅನ್ನು ಹಿಂತಿರುಗಿಸುತ್ತದೆ.
- ಸಂಪೂರ್ಣ ಸ್ಥಿತಿ ನೋಟಿಫಿಕೇಶನ್: `notify_ready`, `notify_reloading` (`MONOTONIC_USEC` ಸಹಿತ), `notify_stopping`, `notify_status` ಮತ್ತು `notify_watchdog` ಅನ್ನು ಒದಗಿಸುತ್ತದೆ.
- ಸಾಕೆಟ್ ಆಕ್ಟಿವೇಶನ್ ವಿಶ್ಲೇಷಣೆ: `LISTEN_PID` ಅನ್ನು ಪರಿಶೀಲಿಸಿ `LISTEN_FDS` ಮತ್ತು `LISTEN_FDNAMES` ಅನ್ನು ವಿಶ್ಲೇಷಿಸುತ್ತದೆ.
- ಅಸಿಂಕ್ರನಸ್ ಸಿಗ್ನಲ್-ಸುರಕ್ಷಿತ ಕ್ಯಾಪ್ಚರ್: `SIGHUP` (ರೀಲೋಡ್) ಮತ್ತು `SIGTERM`/`SIGINT` (ಶಟ್‌ಡೌನ್) ಅನ್ನು ಕ್ಯಾಪ್ಚರ್ ಮಾಡುತ್ತದೆ; ಶಟ್‌ಡೌನ್‌ಗೆ ರೀಲೋಡ್‌ಗಿಂತ ಹೆಚ್ಚಿನ ಆದ್ಯತೆ ಇದೆ.
- ಎಲೆಗ್ಯಂಟ್ ಡ್ರೇನಿಂಗ್ ಗೇಟಿಂಗ್: `DrainGate` ಡ್ರೇನಿಂಗ್ ಆರಂಭವಾದ ನಂತರ ಹೊಸ ಕಾರ್ಯಗಳನ್ನು ನಿರಾಕರಿಸುತ್ತದೆ ಮತ್ತು ಎಲ್ಲ `DrainGuard`ಗಳು ಬಿಡುಗಡೆಯಾಗುವವರೆಗೆ ಕಾಯುತ್ತದೆ ಅಥವಾ ಟೈಮ್‌ಔಟ್ ಹಿಂತಿರುಗಿಸುತ್ತದೆ; `reload_with_drain` ಮತ್ತು `shutdown_with_drain` ಆರ್ಕೆಸ್ಟ್ರೇಶನ್ ವಿಧಾನಗಳನ್ನು ಒದಗಿಸುತ್ತದೆ.
- ಇನ್-ಪ್ಲೇಸ್ ಹಾಟ್-ರಿಪ್ಲೇಸ್‌ಮೆಂಟ್: Unixನಲ್ಲಿ `reexec` ಅನ್ನು `execve` ಮೂಲಕ ಹ

## ಇಂಟರ್ಫೇಸ್

- `GracefulReload`、`LinuxReload`（Linux ಮಾತ್ರ）、`WarnReload`、`PlatformReload`、`platform()` : ಕ್ರಾಸ್‌ಪ್ಲಾಟ್‌ಫಾರ್ಮ್ ಗ್ರೇಸ್‌ಫುಲ್ ರಿಸ್ಟಾರ್ಟ್ ವೈಶಿಷ್ಟ್ಯಗಳು ಮತ್ತು ಡೀಫಾಲ್ಟ್ ಇನ್‌ಸ್ಟಾನ್ಸ್‌ಗಳು.
- `notify_raw(state)`、`notify_ready()`、`notify_reloading()`、`notify_stopping()`、`notify_status(text)`、`notify_watchdog()` : systemd ನೋಟಿಫಿಕೇಶನ್ ಸಂದೇಶಗಳನ್ನು ಕಳುಹಿಸುತ್ತದೆ.
- `listen_fd_li()`、`parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)` : ವಾರಸೀಯಾಗಿ ಪಡೆದ ಲಿಸ್ಟೆನಿಂಗ್ ಡಿಸ್ಕ್ರಿಪ್ಟರ್‌ಗಳನ್ನು ವಿಶ್ಲೇಷಿಸುತ್ತದೆ.
- `install()`、`poll()`、`take()`、`clear()` : `Signal::Reload` / `Signal::Shutdown` ಅನ್ನು ನೋಂದಾಯಿಸಿ ಮತ್ತು ಸೇವಿಸುತ್ತದೆ.
- `DrainGate`、`DrainGuard` : ಹೊಸ ಕಾರ್ಯಗಳ ಪ್ರವೇಶವನ್ನು ನಿಯಂತ್ರಿಸಿ ಮತ್ತು ಡ್ರೇನ್‌ ಕಾಯಾಚರಣೆಯನ್ನು ನಿರ್ವಹಿಸುತ್ತದೆ.
- `reexec(bin_path, arg_li)` : ಗುರಿ ಫೈಲ್ ಅಸ್ತಿತ್ವದಲ್ಲಿದೆ ಎಂದು ಪರಿಶೀಲಿಸಿದ ನಂತರ ಅದೇ ಸ್ಥಳದಲ್ಲಿ ಹೊಸ ಬೈನರಿಯನ್ನು ಪ್ರವರ್ತಿಸುತ್ತದೆ.

## ಬಳಕೆ ಪ್ರದರ್ಶನ

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // ಪ್ರಸ್ತುತ ಪ್ಲಾಟ್‌ಫಾರ್ಮ್‌ನ ಗ್ರೇಸ್‌ಫುಲ್ ರಿಸ್ಟಾರ್ಟ್ ಅನುಷ್ಠಾನವನ್ನು ಪಡೆಯಿರಿ (Linux ನಲ್ಲಿ systemd ಸಕ್ರಿಯಗೊಳಿಸಲಾಗುತ್ತದೆ, ಉಳಿದ ಪ್ಲಾಟ್‌ಫಾರ್ಮ್‌ಗಳಲ್ಲಿ ಎಚ್ಚರಿಕೆಯೊಂದಿಗೆ ಹಿಮ್ಮೆಟ್ಟಲಾಗುತ್ತದೆ)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // ಸಿಗ್ನಲ್ ಪ್ರಕಾರ ಗ್ರೇಸ್‌ಫುಲ್ ಮರುಲೋಡ್ ಅಥವಾ ಶಟ್‌ಡೌನ್ ಡ್ರೇನ್‌ ಅನ್ನು ಪ್ರವರ್ತಿಸಿ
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
