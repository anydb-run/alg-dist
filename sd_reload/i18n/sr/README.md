# sd_reload

Библиотека за systemd обавештења, активацију сокета, хватање сигнала, елегантно празњење и топлу замену на месту, искључиво написана у Rust-у.

Нема C зависности од `libsystemd`; подржава оперативни режим `Type=notify` и `ExecReload=kill -HUP $MAINPID`, омогућавајући служби да након атомске замене бинарне датотеке у `/opt/bin`, без губитка `$MAINPID`, безбедно испразни захтеве у току и на месту пребаци на нову слику.

## Карактеристике

- Апстракција независна од платформе: `GracefulReload` обједињује сигнале, обавештења о стању, дескрипторе за слушање и топлу замену на месту; на Linux-у се користи `LinuxReload`, док остале платформе подразумевано користе `WarnReload` (исписује упозорење и прескаче), уз могућност накнадног повезивања нових имплементација по потреби.
- `sd_notify` искључиво у Rust-у: подржава обичне путање и Linux апстрактне сокете (префикс `@`); када `NOTIFY_SOCKET` није подешен, тихо враћа `Ok(false)`.
- Потпуна обавештења о стању: пружа `notify_ready`, `notify_reloading` (укључујући `MONOTONIC_USEC`), `notify_stopping`, `notify_status` и `notify_watchdog`.
- Парсирање активације сокета: проверава `LISTEN_PID` и парсира `LISTEN_FDS` и `LISTEN_FDNAMES`.
- Асинхрон и безбедан захват сигнала: хвата `SIGHUP` (поновно учитавање) и `SIGTERM`/`SIGINT` (искључивање); приоритет искључивања има предност над поновним учитавањем.
- Елегантна контрола празњења: `DrainGate` одбија нове задатке након почетка празњења и чека ослобађање свих `DrainGuard` објеката или истеклог рока; пружа координационе методе `reload_with_drain` и `shutdown_with_drain`.
- Топла замена на месту: `reexec` на Unix-у помоћу `execve` учитава нову бинарну датотеку на месту и задржава PID процеса; у случају неуспеха аутоматски враћа контролу празњења и пријављује готовост.

## Интерфејси

- `GracefulReload`, `LinuxReload` (само Linux), `WarnReload`, `PlatformReload`, `platform()`: карактеристике елегантног поновног покретања независно од платформе и подразумеване инстанце.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: шаљу systemd поруке обавештења.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: парсирају наслеђене дескрипторе за слушање.
- `install()`, `poll()`, `take()`, `clear()`: региструју и конзумирају `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard`: контролишу прихватање нових задатака и чекање на завршетак празњења.
- `reexec(bin_path, arg_li)`: након провере постојања циљне датотеке, извршава нову бинарну датотеку на месту.

## Пример употребе

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Добија имплементацију елегантног поновног покретања за тренутну платформу (на Linux-у се укључује systemd, на осталим платформама упозорење и повлачење)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Извршава елегантно поновно учитавање или празњење при искључивању на основу сигнала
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
