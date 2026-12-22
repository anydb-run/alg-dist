# sd_reload

Бібліятэка на чыстым Rust для паведамленняў systemd, актыўцыі сокетаў, захопу сігналаў, грацыёзнага дэйнінгу і гарачай замены на месцы.

Няма залежнасцей ад C-бібліятэкі `libsystemd`; адаптацыя да рэжымаў эксплуатацыі `Type=notify` і `ExecReload=kill -HUP $MAINPID`, дзякуючы чаму пасля атамарнай замены бінарніка ў `/opt/bin` служба можа бяспечна дэйндравашчы запыты, якія ўжо выконваюцца, і замяніць новы імідж на месцы, не страціўшы `$MAINPID`.

## Асаблівасці

- Кросплатформенныя абстрактныя рысы: `GracefulReload` адзіна аб'ядноўвае сігналы, паведамленні пра стан, дэскрыптары слухання і гарачую замену на месцы; на Linux выкарыстоўваецца `LinuxReload`, а на іншых платформах паводле змаўчання — `WarnReload`, які выдае папярэджанне і прапускае аперацыю; пазней па патрэбе можна падключыць новыя рэалізацыі.
- `sd_notify` на чыстым Rust: падтрымлівае звычайныя шляхі і абстрактныя сокеты Linux (з прыстаўкай `@`); калі `NOTIFY_SOCKET` не зададзены, ціха вяртае `Ok(false)`.
- Поўны набор паведамленняў пра стан: даступныя `notify_ready`, `notify_reloading` (з `MONOTONIC_USEC`), `notify_stopping`, `notify_status` і `notify_watchdog`.
- Разбор актыўцыі сокетаў: праверка `LISTEN_PID` і разбор `LISTEN_FDS` і `LISTEN_FDNAMES`.
- Асінхронны бяспечны захоп сігналаў: захоп `SIGHUP` (перазагрузка) і `SIGTERM`/`SIGINT` (спыненне); прыярытэт спрашэння вышэйшы, чым прыярытэт перазагрузкі.
- Кантроль грацыёзнага дэйнінгу: `DrainGate` адхіляе новыя задачы пасля пачатку дэйнінгу і чакае, пакуль усе `DrainGuard` не будуць вызваленыя, або вяртае памылку таймаўту; даступныя метады аркестрацыі `reload_with_drain` і `shutdown_with_drain`.
- Гарачая замена на месцы: `reexec` на Unix праз `execve` загружае новы бінарнік на месцы, захоўваючы PID працэсу; у выпадку няўдачы аўтаматычна аднаўляе кантроль і паведамляе пра гатоўнасць.

## Інтэрфейсы

- `GracefulReload`, `LinuxReload` (толькі Linux), `WarnReload`, `PlatformReload`, `platform()`: кросплатформенныя рысы грацыёзнай перазагрузкі і іх прымяркі паводле змаўчання.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: адпраўка паведамленняў systemd.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: разбор унаслідаваных дэскрыптараў слухання.
- `install()`, `poll()`, `take()`, `clear()`: рэгістрацыя і апрацоўка `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard`: кантроль дапуску новых задач і чакання дэйнінгу.
- `reexec(bin_path, arg_li)`: перад выкананнем новага бінарніка на месцы працуе праверка наяўнасці мэтавага файла.

## Прыклад выкарыстання

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Атрымаць рэалізацыю грацыёзнай перазагрузкі для бягучай платформы (на Linux уключаецца systemd, на астатніх платформах выдаецца папярэджанне і ажыццяўляецца вяртанне да запаснога варыянта)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Выканаць грацыёзную перазагрузку або дэйнінг пры спрашэнні ў адказ на сігнал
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
