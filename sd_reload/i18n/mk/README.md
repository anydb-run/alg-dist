# sd_reload

Библиотека реализирана целосно во Rust за systemd-известувања, активација на сокови, фаќање сигнали, елегантно празнење и топла замена на самото место.

Без зависности од C-библиотеката `libsystemd`, приспособена за режимите на одржување `Type=notify` и `ExecReload=kill -HUP $MAINPID`, овозможувајќи сервисот, по атомска замена на бинарниот датотека во `/opt/bin`, безбедно да ги празни во текот на барањата и на самото место да префрли на новата слика, без да го изгуби `$MAINPID`.

## Карактеристики

- Платформски апстрактни карактеристики: `GracefulReload` единствено ги обединува сигналите, известувањата за состојбата, дескрипторите за слушање и топлата замена на самото место; на Linux се користи `LinuxReload`, а на другите платформи по подразбирање се користи `WarnReload` за исписување предупредувања и прескокнување, со можност подоцна да се додадат нови имплементации според потребите.
- Чист Rust `sd_notify`: поддржува обични патеки и Linux-апстрактни сокови (со префикс `@`); кога `NOTIFY_SOCKET` не е поставен, тивко враќа `Ok(false)`.
- Целосни известувања за состојба: обезбедува `notify_ready`, `notify_reloading` (вклучувајќи `MONOTONIC_USEC`), `notify_stopping`, `notify_status` и `notify_watchdog`.
- Решавање на активацијата на сокови: ги проверува `LISTEN_PID` и ги анализира `LISTEN_FDS` и `LISTEN_FDNAMES`.
- Асинхроно и безбедно фаќање сигнали: ги фаќа `SIGHUP` (превчитување) и `SIGTERM`/`SIGINT` (исклучување); приоритетот на исклучувањето е повисок од оној на превчитувањето.
- Елегантна контрола на празнењето: `DrainGate` ги одбива новите задачи по почетокот на празнењето и чека сите `DrainGuard` да се ослободат или враќа грешка поради истек на времето; обезбедува методи за координација `reload_with_drain` и `shutdown_with_drain`.
- Топла замена на самото место: `reexec` на Unix преку `execve` го вчитува новиот бинарен датотека на самото место и го зачувува процесниот PID; во случај на неуспех автоматски го враќа контролорот на празнење и известува дека е подготвен.

## Интерфејси

- `GracefulReload`, `LinuxReload` (само на Linux), `WarnReload`, `PlatformReload`, `platform()`: платформски апстрактни карактеристики за елегантно рестартирање и стандардна инстанца.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: испраќаат порачки за systemd-известувања.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: ги анализираат наследените дескриптори за слушање.
- `install()`, `poll()`, `take()`, `clear()`: ги регистрираат и ги консумираат `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard`: го контролираат приемот на нови задачи и чекањето за празнење.
- `reexec(bin_path, arg_li)`: го проверува постоењето на целниот датотека и потоа на самото место го извршува новиот бинарен датотека.

## Пример за употреба

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Добиј ја имплементацијата за елегантно рестартирање на тековната платформа (на Linux се активира systemd, а на другите платформи се враќа предупредување)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Изврши елегантно превчитување или празнење при исклучување според сигналот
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
