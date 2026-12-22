# sd_reload

Библиотека на чистом Rust для уведомлений systemd, активации сокетов, перехвата сигналов, изящного завершения и горячей замены на месте.

Ноль зависимостей от C-библиотеки `libsystemd`; поддержка режимов `Type=notify` и `ExecReload=kill -HUP $MAINPID`, позволяющих после атомарной замены бинарного файла в `/opt/bin` безопасно завершить текущие запросы и заменить образ на месте без потери `$MAINPID`.

## Возможности

- Кроссплатформенная абстракция: `GracefulReload` объединяет сигналы, уведомления о состоянии, дескрипторы слушания и горячую замену на месте; на Linux используется `LinuxReload`, на других платформах по умолчанию применяется `WarnReload`, который выводит предупреждение и пропускает операцию, а в дальнейшем может быть дополнен новыми реализациями.
- Чистый Rust-аналог `sd_notify`: поддержка обычных путей и абстрактных сокетов Linux (с префиксом `@`); если `NOTIFY_SOCKET` не установлен, тихо возвращается `Ok(false)`.
- Полные уведомления о состоянии: `notify_ready`, `notify_reloading` (включая `MONOTONIC_USEC`), `notify_stopping`, `notify_status` и `notify_watchdog`.
- Разбор активации сокетов: проверка `LISTEN_PID` и разбор `LISTEN_FDS` и `LISTEN_FDNAMES`.
- Асинхронный и безопасный перехват сигналов: перехват `SIGHUP` (перезагрузка) и `SIGTERM`/`SIGINT` (остановка); приоритет остановки выше, чем у перезагрузки.
- Шлюз изящного завершения: `DrainGate` отклоняет новые задачи после начала завершения, ожидая освобождения всех `DrainGuard` или возвращая ошибку по таймауту; предоставляет методы `reload_with_drain` и `shutdown_with_drain` для координации.
- Горячая замена на месте: `reexec` на Unix загружает новый бинарный файл на месте через `execve`, сохраняя PID процесса; в случае ошибки шлюз автоматически восстанавливается и сообщается о готовности.

## Интерфейсы

- `GracefulReload`, `LinuxReload` (только Linux), `WarnReload`, `PlatformReload`, `platform()`: кроссплатформенные средства изящной перезагрузки и экземпляр по умолчанию.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: отправка сообщений уведомлений systemd.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: разбор унаследованных дескрипторов слушания.
- `install()`, `poll()`, `take()`, `clear()`: регистрация и обработка `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard`: контроль допуска новых задач и ожидание завершения.
- `reexec(bin_path, arg_li)`: проверка существования целевого файла и выполнение нового бинарного файла на месте.

## Пример использования

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Получение реализации изящной перезагрузки для текущей платформы (на Linux включается systemd, на остальных платформах — возврат с предупреждением)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Выполнение изящной перезагрузки или завершение с ожиданием по сигналу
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
