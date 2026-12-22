# sd_reload

Бібліотека на чистому Rust для сповіщень systemd, активації сокетів, перехоплення сигналів, коректного завершення та гарячого заміщення на місці.

Жодних залежностей від C-бібліотеки `libsystemd`; адаптована до режимів обслуговування `Type=notify` та `ExecReload=kill -HUP $MAINPID`, завдяки чому після атомарної заміни двійкового файлу в `/opt/bin` сервіс може безпечно завершити поточні запити, не втрачаючи `$MAINPID`, і замінити образ на місці.

## Можливості

- Кросплатформна абстракція: `GracefulReload` уніфіковано обгортає сигнали, сповіщення про стан, дескриптори прослуховування та гаряче заміщення на місці; на Linux використовується `LinuxReload`, а на інших платформах за замовчуванням застосовується `WarnReload`, який виводить попередження й пропускає операцію — згодом можна додати нові реалізації за потреби.
- Чистий Rust-аналог `sd_notify`: підтримує звичайні шляхи та абстрактні сокети Linux (з префіксом `@`); якщо `NOTIFY_SOCKET` не встановлено, тихо повертає `Ok(false)`.
- Повне сповіщення про стан: надає `notify_ready`, `notify_reloading` (включно з `MONOTONIC_USEC`), `notify_stopping`, `notify_status` та `notify_watchdog`.
- Розбір активації сокетів: перевіряє `LISTEN_PID` і розбирає `LISTEN_FDS` та `LISTEN_FDNAMES`.
- Асинхронне безпечне перехоплення сигналів: перехоплює `SIGHUP` (перезавантаження) та `SIGTERM`/`SIGINT` (вимкнення); вимкнення має вищий пріоритет, ніж перезавантаження.
- Контроль коректного завершення: `DrainGate` відхиляє нові завдання після початку завершення й очікує звільнення всіх `DrainGuard` або повертає помилку за спливанням часу; надає методи координації `reload_with_drain` та `shutdown_with_drain`.
- Гаряче заміщення на місці: `reexec` на Unix за допомогою `execve` завантажує новий двійковий файл на місці, зберігаючи PID процесу; у разі невдачі автоматично відновлює контроль завершення та повідомляє про готовність.

## Інтерфейси

- `GracefulReload`, `LinuxReload` (тільки для Linux), `WarnReload`, `PlatformReload`, `platform()`: кросплатформні засоби коректного перезапуску та екземпляр за замовчуванням.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: відправка повідомлень сповіщення systemd.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: розбір успадкованих дескрипторів прослуховування.
- `install()`, `poll()`, `take()`, `clear()`: реєстрація та обробка `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard`: керування допуском нових завдань і очікуванням завершення.
- `reexec(bin_path, arg_li)`: перевіряє наявність цільового файлу й виконує новий двійковий файл на місці.

## Приклад використання

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Отримати реалізацію коректного перезапуску для поточної платформи (на Linux увімкнути systemd, на решті платформ вивести попередження й перейти до резервного варіанта)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Виконати коректне перезавантаження або завершення з очікуванням завершення завдань залежно від сигналу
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
