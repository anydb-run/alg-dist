# sd_reload

Llyfrgell Rust pur ar gyfer hysbysiadau systemd, gweithrediad soced, dalio signalau, gwaredu'n dda ac ailosod poeth ar y safle.

Dim ddibyniaeth C ar `libsystemd`; yn cyd-fynd â'r modd gweithredu `Type=notify` a `ExecReload=kill -HUP $MAINPID`, gan alluogi gwasanaeth i waredu gofynion sydd ar eu ffordd yn ddiogel a chnewyllu i'r delw newydd ar y safle ar ôl ailosod y ffeil binedig yn atomig o `/opt/bin`, heb golli `$MAINPID`.

## Nodweddion

- Nodwedd haniaethu trawsblwyf: mae `GracefulReload` yn unio signalau, hysbysiadau cyflwr, disgrifwyr gwrando ac ailosod poeth ar y safle; mae Linux yn defnyddio `LinuxReload`, tra bod llwyfannau eraill yn defnyddio `WarnReload` yn ddiofyn i allbynnu rhybudd a neilltuo, ac gellir ychwanegu gweithrediadau newydd yn ddiweddarach os oes angen.
- `sd_notify` Rust pur: yn cefnogi llwybrau cyffredin a chyswltiau haniaethol Linux (rhagflaenydd `@`); pan nad yw `NOTIFY_SOCKET` wedi'i osod, mae'n dychwelyd `Ok(false)` yn dawel.
- Hysbysiadau cyflwr cyflawn: yn darparu `notify_ready`, `notify_reloading` (gan gynnwys `MONOTONIC_USEC`), `notify_stopping`, `notify_status` a `notify_watchdog`.
- Dadansoddi gweithrediad soced: yn gwirio `LISTEN_PID` ac yn dadansoddi `LISTEN_FDS` a `LISTEN_FDNAMES`.
- Dalio signalau asyncron yn ddiogel: yn dal `SIGHUP` (ail-lwytho) a `SIGTERM`/`SIGINT` (diffodd); mae blaenoriaeth diffodd yn uwch na hail-lwytho.
- Geidwad gwaredu'n dda: mae `DrainGate` yn gwrthod tasgau newydd ar ôl gwaredu, ac yn aros nes i bob `DrainGuard` gael ei ryddhau neu'n dychwelyd amser allan; yn darparu dulliau trefnu `reload_with_drain` a `shutdown_with_drain`.
- Ailosod poeth ar y safle: mae `reexec` yn defnyddio `execve` ar Unix i lwytho'r ffeil binedig newydd ar y safle a chadw PID y broses; os methu, mae'n adfer y geidwad yn awtomatig ac yn adrodd bod yn barod.

## Rhyngwyneb

- `GracefulReload`、`LinuxReload`（Linux yn unig）、`WarnReload`、`PlatformReload`、`platform()`：nodweddion ailgychwyn esmwyth traws-lwyfan ac enghreifftiau rhagosodedig.
- `notify_raw(state)`、`notify_ready()`、`notify_reloading()`、`notify_stopping()`、`notify_status(text)`、`notify_watchdog()`：anfon negeseuon hysbysu systemd.
- `listen_fd_li()`、`parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`：dadansoddi disgrifwyr gwrando etifeddol.
- `install()`、`poll()`、`take()`、`clear()`：cofrestru a defnyddio `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`、`DrainGuard`：rheoli derbyniad tasgau newydd ac aros am ddraenio.
- `reexec(bin_path, arg_li)`：gwirio bod y ffeil darged yn bodoli, yna gweithredu'r binari newydd yn ei le.

## Arddangosiad defnydd

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Cael gweithrediad ailgychwyn esmwyth y platfform cyfredol（Linux yn galluogi systemd, platfformau eraill yn rhybuddio ac yn cwympo'n ôl）
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Gweithredu ail-lwytho esmwyth neu ddraenio stopio yn ôl y signal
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
