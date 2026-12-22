# sd_reload

Rust hutsez gauzatutako systemd jakinarazpenen, soket-aktibazioaren, seinaleen harrapaketaren, hustutze dotorearen eta lekualdeta beroaren liburutegia.

`libsystemd` C mendekotasunik gabe, `Type=notify` eta `ExecReload=kill -HUP $MAINPID` mantentze-laneko moduetara egokituta; horri esker, zerbitzuak `/opt/bin` direktorioan binarioa atomikoki ordezkatu ondoren, segurtasunez hustu ditzake zeharka dauden eskaerak eta irudi berrira lekualdatu bere lekuan, `$MAINPID` galdu gabe.

## Ezaugarriak

- Plataforma anitzeko abstrakzio-ezaugarria: `GracefulReload`-ek modu bateratuan biltzen ditu seinaleak, egoera-jakinarazpenak, entzute-deskriptoreak eta lekualdeta beroa; Linuxek `LinuxReload` erabiltzen du, eta beste plataformek, berez, `WarnReload` erabiltzen dute ohartarazpena emateko eta saltatzeko; aurrerago, behar den moduan, implementazio berriak sar daitezke.
- Rust hutsezko `sd_notify`: bide arruntak eta Linuxeko sokete abstraktuak (`@` prefikioa) onartzen ditu; `NOTIFY_SOCKET` ezarrita ez badago, isilean `Ok(false)` itzultzen du.
- Egoera-jakinarazpen osoa: `notify_ready`, `notify_reloading` (`MONOTONIC_USEC` barne), `notify_stopping`, `notify_status` eta `notify_watchdog` eskaintzen ditu.
- Soket-aktibazioaren analisia: `LISTEN_PID` egiaztatzen du eta `LISTEN_FDS` zein `LISTEN_FDNAMES` deskodetzen ditu.
- Seinaleen harrapaketa asinkrono eta segurua: `SIGHUP` (berrabiaraztea) eta `SIGTERM`/`SIGINT` (itzaltzea) harrapatzen ditu; itzalteko lehentasuna berrabiaraztearena baino handiagoa da.
- Hustutze dotorearen atalasea: `DrainGate`-ek hustutzearen ondoren etorritako zeregin berriak ukatzen ditu, eta `DrainGuard` guztiek askatu arte itxaroten du edo denbora-muga gainditzearekin itzultzen du; `reload_with_drain` eta `shutdown_with_drain` metodoak eskaintzen ditu koordinaziorako.
- Lekualdeta beroa: `reexec`-ek Unixen `execve` bidez binario berria bere lekuan kargatzen du, prozesuaren PIDa gordeaz; huts eginez gero, atalasea automatikoki lehengoratzen du eta prestutasuna jakinarazten du.

## Interfazeak

- `GracefulReload`, `LinuxReload` (Linuxetan bakarrik), `WarnReload`, `PlatformReload`, `platform()`: plataforma anitzeko berrabiarazte dotorearen ezaugarria eta berezko instantzia.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: systemd jakinarazpen-mezuak bidaltzeko.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: oinordetzan jasotako entzute-deskriptoreak deskodetzeko.
- `install()`, `poll()`, `take()`, `clear()`: `Signal::Reload` / `Signal::Shutdown` erregistratzeko eta kontsumitzeko.
- `DrainGate`, `DrainGuard`: zeregin berrien sarrera kontrolatzeko eta hustutzearen itxaropena kudeatzeko.
- `reexec(bin_path, arg_li)`: helburuko fitxategia existitzen dela egiaztatu ondoren, binario berria bere lekuan exekutatzen du.

## Erabilera-adibidea

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Lortu uneko plataformarako berrabiarazte dotorearen implementazioa (Linuxen systemd aktibatzen da; gainerako plataformetan, ohartarazpenarekin atzera egiten da)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Exekutatu berrabiarazte dotorea edo itzalteko hustutzea seinalearen arabera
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
