# sd_reload

Isang library na purong Rust para sa mga notification ng systemd, socket activation, signal capture, graceful draining, at in-place hot replacement.

Walang anumang `libsystemd` C dependency; angkop sa mga ops mode na `Type=notify` at `ExecReload=kill -HUP $MAINPID`, kaya't matapos ang atomic na pagpapalit ng binary sa `/opt/bin`, ligtas na madadrain ang mga in-flight request at mapapalitan ang running image sa lugar nang hindi nawawala ang `$MAINPID`.

## Mga Tampok

- Cross-platform na abstracted trait: pinag-iisa ng `GracefulReload` ang signal, status notification, listener descriptor, at in-place hot replacement; sa Linux ay gumagamit ng `LinuxReload`, habang sa ibang platform ay default na `WarnReload` ang maglabas ng alerto at lalaktawan ang proseso, at maaaring idagdag ang mga bagong implementasyon sa hinaharap ayon sa pangangailangan.
- Purong Rust na `sd_notify`: sumusuporta sa ordinaryong path at Linux abstract socket (may `@` prefix), at kung hindi naka-set ang `NOTIFY_SOCKET`, tahimik itong nagbabalik ng `Ok(false)`.
- Kumpletong status notification: nagbibigay ng `notify_ready`, `notify_reloading` (kasama ang `MONOTONIC_USEC`), `notify_stopping`, `notify_status`, at `notify_watchdog`.
- Socket activation parsing: ini-verify ang `LISTEN_PID` at ini-parse ang `LISTEN_FDS` at `LISTEN_FDNAMES`.
- Asynchronous at signal-safe na capture: kinukuha ang `SIGHUP` (reload) at `SIGTERM`/`SIGINT` (shutdown); ang shutdown ay mas mataas ang priority kaysa sa reload.
- Graceful drain gate: tinatanggihan ng `DrainGate` ang bagong task matapos magsimula ang draining, at naghihintay hanggang sa lahat ng `DrainGuard` ay mailabas o mag-timeout; may `reload_with_drain` at `shutdown_with_drain` na orkhestrasyon method.
- In-place hot replacement: sa Unix, ginagamit ng `reexec` ang `execve` para i-load ang bagong binary sa lugar habang pinapanatili ang PID ng proseso; kung mabigo, awtomatiko nitong ibinabalik ang gate at inuulat ang pagiging ready.

## Mga Interface

- `GracefulReload`, `LinuxReload` (Linux lamang), `WarnReload`, `PlatformReload`, `platform()`: cross-platform na graceful restart trait at default instance.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: nagpapadala ng mga systemd notification message.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: nagpa-parse ng mga na-inherit na listener descriptor.
- `install()`, `poll()`, `take()`, `clear()`: nagre-register at kumokonsumo ng `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard`: kumokontrol sa pagpasok ng bagong task at sa paghihintay para sa draining.
- `reexec(bin_path, arg_li)`: pagkatapos i-verify na umiiral ang target na file, inisaagawa ang bagong binary sa lugar.

## Halimbawa ng Paggamit

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Kunin ang graceful restart implementation ng kasalukuyang platform (ginagamit ang systemd sa Linux, at nagfa-fallback sa alerto sa ibang platform)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Isagawa ang graceful reload o shutdown draining ayon sa signal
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
