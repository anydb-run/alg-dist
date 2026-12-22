# sd_reload

Bibliotekë e implementuar plotësisht në Rust për njoftimet systemd, aktivizimin e soketeve, kapjen e sinjaleve, zbrazjen e kontrolluar dhe zëvendësimin në vend pa ndërprerje.

Pa asnjë varësi C nga `libsystemd`, përshtatet me `Type=notify` dhe me skemën e administrimit `ExecReload=kill -HUP $MAINPID`, duke mundësuar që shërbimi, pas zëvendësimit atomik të binarit në `/opt/bin`, të zbrazë me siguri kërkesat në proces dhe të kalojë në imazhin e ri në vend, pa humbur `$MAINPID`.

## Karakteristika

- Abstraksion shumëplatformësh: `GracefulReload` mbështjell në mënyrë të unifikuar sinjalet, njoftimet e gjendjes, deskriptorët e dëgjimit dhe zëvendësimin në vend pa ndërprerje; Linux përdor `LinuxReload`, ndërsa platformat e tjera përdorin si parazgjedhje `WarnReload` për të nxjerrë paralajmërime dhe për ta anashkaluar procesin, duke mundësuar më pas integrimin e implementimeve të reja sipas nevojës.
- `sd_notify` i pastër në Rust: mbështet si shtigjet e zakonshme, ashtu edhe soketet abstrakte të Linux-it (me parashtesën `@`); kur `NOTIFY_SOCKET` nuk është vendosur, kthen qetësisht `Ok(false)`.
- Njoftime të plota të gjendjes: ofron `notify_ready`, `notify_reloading` (përfshirë `MONOTONIC_USEC`), `notify_stopping`, `notify_status` dhe `notify_watchdog`.
- Analizimi i aktivizimit të soketeve: verifikon `LISTEN_PID` dhe analizon `LISTEN_FDS` dhe `LISTEN_FDNAMES`.
- Kapje asinkrone dhe e sigurt e sinjaleve: kap `SIGHUP` (rëngarkim) dhe `SIGTERM`/`SIGINT` (ndalim); ndalimi ka prioritet mbi rëngarkimin.
- Kontroll i zbrazjes: `DrainGate` refuzon detyrat e reja pasi fillon zbrazja dhe pret çlirimin e të gjitha `DrainGuard`-eve ose kthen një skadim kohe; ofron metodat e koordinimit `reload_with_drain` dhe `shutdown_with_drain`.
- Zëvendësim në vend pa ndërprerje: `reexec` përdor `execve` në Unix për të ngarkuar në vend binarin e ri, duke ruajtur PID-in e procesit; në rast dështimi, rivendos automatikisht kontrollin e zbrazjes dhe raportohet gati.

## Interfaça

- `GracefulReload`, `LinuxReload` (vetëm Linux), `WarnReload`, `PlatformReload`, `platform()`: karakteristika për rindërtim të kontrolluar në shumë platforma dhe instanca parazgjedhëse.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: dërgojnë mesazhe njoftimi systemd.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: analizojnë deskriptorët e dëgjimit të trashëguar.
- `install()`, `poll()`, `take()`, `clear()`: regjistrojnë dhe konsumojnë `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard`: kontrollojnë pranimin e detyrave të reja dhe pritjen për përfundimin e zbrazjes.
- `reexec(bin_path, arg_li)`: pas verifikimit se skedari i synuar ekziston, ekzekuton në vend binarin e ri.

## Demonstrim përdorimi

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Merr implementimin e rinisjes elegante të platformës aktuale (Linux aktivizon systemd, platformat e tjera paralajmërojnë dhe kthehen në zgjidhjen rezervë)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Sipas sinjalit, kryen rikarikim elegant ose zbrazje gjatë ndalimit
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
