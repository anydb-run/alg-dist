# sd_reload

Библиотека, реализирана изцяло на Rust, за уведомления на systemd, активиране по сокет, заснемане на сигнали, елегантно изпразване и гореща подмяна на място.

Без зависимости от C библиотеката `libsystemd`, съвместима с режимите на експлоатация `Type=notify` и `ExecReload=kill -HUP $MAINPID`, което позволява след атомарна подмяна на двоичния файл в `/opt/bin` услугата безопасно да изпразни висящите заявки и да превключи на новия образ, без да губи `$MAINPID`.

## Характеристики

- Кросплатформена абстракция: `GracefulReload` обединява сигнали, известия за състоянието, слушателски дескриптори и гореща подмяна на място; за Linux се използва `LinuxReload`, а за останалите платформи по подразбиране се използва `WarnReload`, който издава предупреждение и пропуска операцията, като впоследствие могат да се добавят нови реализации по желание.
- Изцяло Rust `sd_notify`: поддържа както обикновени пътища, така и абстрактни сокети на Linux (с префикс `@`); ако `NOTIFY_SOCKET` не е зададен, тихо връща `Ok(false)`.
- Пълни известия за състоянието: предоставя `notify_ready`, `notify_reloading` (включително `MONOTONIC_USEC`), `notify_stopping`, `notify_status` и `notify_watchdog`.
- Разбор на активирането по сокет: проверява `LISTEN_PID` и разбира `LISTEN_FDS` и `LISTEN_FDNAMES`.
- Асинхронно и безопасно заснемане на сигнали: заснема `SIGHUP` (презареждане) и `SIGTERM`/`SIGINT` (спиране); спирането има приоритет пред презареждането.
- Вентил за елегантно изпразване: `DrainGate` отказва нови задачи след началото на изпразването и чака всички `DrainGuard` да бъдат освободени или връща грешка при изтичане на времето; предоставя методите `reload_with_drain` и `shutdown_with_drain` за оркестрация.
- Гореща подмяна на място: `reexec` използва `execve` под Unix за зареждане на новия двоичен файл на място, като запазва PID-а на процеса; при неуспех автоматично възстановява вентила и съобщава, че е готово.

## Интерфейси

- `GracefulReload`, `LinuxReload` (само за Linux), `WarnReload`, `PlatformReload`, `platform()`: кросплатформени функции за елегантно рестартиране и инстанция по подразбиране.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: изпращат съобщения за уведомления на systemd.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: разбират наследените слушателски дескриптори.
- `install()`, `poll()`, `take()`, `clear()`: регистрират и потребяват `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard`: контролират допускането на нови задачи и чакането за изпразване.
- `reexec(bin_path, arg_li)`: проверява дали целевият файл съществува и изпълнява новия двоичен файл на място.

## Демонстрация на употреба

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Получаване на реализацията за елегантно рестартиране за текущата платформа (за Linux се включва systemd, а за останалите платформи се издава предупреждение и се преминава към резервен вариант)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Извършване на елегантно презареждане или спиране с изпразване според сигнала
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
