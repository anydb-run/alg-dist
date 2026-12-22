# sd_reload

Pura-Rusta biblioteko por systemd-notifoj, soketa aktivigo, signalakapto, eleganta malplenigo kaj surloka varma anstataŭigo.

Nula C-dependeco de `libsystemd`; adaptita al la operaciaj reĝimoj `Type=notify` kaj `ExecReload=kill -HUP $MAINPID`, ĝi permesas, ke post atomika anstataŭigo de la binara dosiero en `/opt/bin` la servo sekure malplenigu pendantajn petojn sen perdi `$MAINPID` kaj surloke ŝanĝu al la nova bildo.

## Trajtoj

- Plataformtransa abstraktaĵo: `GracefulReload` unuece kapsulas signalojn, statajn notifojn, aŭskultajn priskribilojn kaj surlokan varman anstataŭigon; Linux uzas `LinuxReload`, aliaj platformoj defaŭlte uzas `WarnReload` por eldoni averton kaj preterlasi la procedon; novaj efektivigoj povos esti aldonitaj laŭbezone.
- Pura Rusta `sd_notify`: subtenas ordinarajn vojojn kaj Linux-abstraktajn soketojn (prefikso `@`); kiam `NOTIFY_SOCKET` ne estas agordita, ĝi silente returnas `Ok(false)`.
- Kompleta statanotifado: disponigas `notify_ready`, `notify_reloading` (inkluzive de `MONOTONIC_USEC`), `notify_stopping`, `notify_status` kaj `notify_watchdog`.
- Analizo de soketa aktivigo: kontrolas `LISTEN_PID` kaj analizas `LISTEN_FDS` kaj `LISTEN_FDNAMES`.
- Asinkrona signalakapto kun sekureco: kaptas `SIGHUP` (reŝargo) kaj `SIGTERM`/`SIGINT` (malŝalto); malŝalto havas pli altan prioritaton ol reŝargo.
- Pordego por eleganta malplenigo: `DrainGate` rifuzas novajn taskojn post komencita malplenigo kaj atendas ĝis ĉiuj `DrainGuard` estas liberigitaj aŭ ĝis tempolimo; disponigas la kunordigajn metodojn `reload_with_drain` kaj `shutdown_with_drain`.
- Surloka varma anstataŭigo: `reexec` sur Unix uzas `execve` por surloke ŝargi novan binaron kaj konservi la procezan PID; ĉe fiasko ĝi aŭtomate restarigas la pordegon kaj raportas rektecon.

## Interfacoj

- `GracefulReload`, `LinuxReload` (nur Linux), `WarnReload`, `PlatformReload`, `platform()`: platformtransaj trajtoj por eleganta restartigo kaj la defaŭlta ekzemplero.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: sendas systemd-notifajn mesaĝojn.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: analizas hereditajn aŭskultajn priskribilojn.
- `install()`, `poll()`, `take()`, `clear()`: registras kaj konsumas `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard`: regas la akcepton de novaj taskoj kaj la atendadon de malplenigo.
- `reexec(bin_path, arg_li)`: post kontrolo de la ekzisto de la cel-dosiero, surloke plenumas la novan binaron.

## Ekzemplo de uzo

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Akiru la efektivigon de eleganta restartigo por la nuna platformo (Linux aktivigas systemd; aliaj platformoj reiras al averto)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Efektigu elegantan reŝargon aŭ malŝaltan malplenigon laŭ signalo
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
