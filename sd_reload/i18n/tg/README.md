# sd_reload

Китоби Rust-и холис барои иттилооти systemd, фаъолсозии сокет, гирифтани сигналҳо, холӣ кардани муназзам ва ивазкунии гарм дар ҷой.

Бе ягон вобастагии C-и `libsystemd`; мутобиқ ба реҷаҳои идоракунии `Type=notify` ва `ExecReload=kill -HUP $MAINPID`, ки пас аз ивазкунии атомии бинарӣ дар `/opt/bin` имкон медиҳад дархостҳои дар раванд бехатар холӣ шаванд ва тасвири нав дар ҷой иваз гардад, бе гум кардани `$MAINPID`.

## Хусусиятҳо

- Хусусияти абстрактии платформаҳои гуногун: `GracefulReload` сигналҳо, иттилооти ҳолат, дескрипторҳои гӯшкунӣ ва ивазкунии гарм дар ҷойро якҷоя мепечонад; дар Linux аз `LinuxReload` ва дар платформаҳои дигар аз `WarnReload` истифода мешавад, ки ҳушдор медиҳад ва иҷроеро сарфи назар мекунад; баъдтар метавон иҷроҳои навро мувофиқи эҳтиёҷ пайваст кард.
- `sd_notify`-и Rust-и холис: роҳҳои оддӣ ва сокетҳои абстрактивии Linux (бо префикси `@`)-ро дастгирӣ мекунад; агар `NOTIFY_SOCKET` муайян нашуда бошад, оромона `Ok(false)`-ро бармегардонад.
- Иттилооти пурраи ҳолат: `notify_ready`, `notify_reloading` (бо `MONOTONIC_USEC`), `notify_stopping`, `notify_status` ва `notify_watchdog`-ро пешниҳод мекунад.
- Таҳлили фаъолсозии сокет: `LISTEN_PID`-ро санҷида, `LISTEN_FDS` ва `LISTEN_FDNAMES`-ро таҳлил мекунад.
- Гирифтани бехатари асинхронии сигналҳо: `SIGHUP` (боргирӣ аз нав) ва `SIGTERM`/`SIGINT` (қатъ кардан)-ро мегирад; афзалияти қатъ кардан аз боргирӣ аз нав баландтар аст.
- Дарвозаи холӣ кардани муназзам: `DrainGate` вазифаҳои навро пас аз оғози холӣ кардан рад мекунад ва то озод шудани ҳамаи `DrainGuard` ё гузаштани муҳлати интизорӣ менишаст; усулҳои тартибдиҳии `reload_with_drain` ва `shutdown_with_drain`-ро пешниҳод мекунад.
- Ивазкунии гарм дар ҷой: `reexec` дар Unix тавассути `execve` бинарии навро дар ҷой бор мекунад ва PID-и равандро нигоҳ медорад; дар сурати нокомӣ дарвозаро худкор барқарор карда, омодагиро хабар медиҳад.

## Интерфейсҳо

- `GracefulReload`, `LinuxReload` (танҳо Linux), `WarnReload`, `PlatformReload`, `platform()`: хусусиятҳои ивазкунии муназзам дар платформаҳои гуногун ва намунаи пешфарз.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: паёмҳои иттилоотии systemd-ро мефиристанд.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: дескрипторҳои гӯшкунеро, ки мерос гирифта шудаанд, таҳлил мекунанд.
- `install()`, `poll()`, `take()`, `clear()`: `Signal::Reload` / `Signal::Shutdown`-ро сабт ва истеъмол мекунанд.
- `DrainGate`, `DrainGuard`: дастрасии вазифаҳои нав ва интизорӣ дар ҳоли холӣ карданро назорат мекунанд.
- `reexec(bin_path, arg_li)`: пас аз санҷидани мавҷудияти файли ҳадаф, бинарии навро дар ҷой иҷро мекунад.

## Намоиши истифода

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Иҷрои ивазкунии муназзамро барои платформаи ҷорӣ ба даст оред (дар Linux systemd фаъол мешавад, дар платформаҳои дигар ба ҳушдор бармегардад)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Мувофиқи сигнал боргирӣ аз нави муназзамро иҷро кунед ё холӣ кардани қатъро анҷом диҳед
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
