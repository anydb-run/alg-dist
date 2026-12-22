# sd_reload

Tiszta Rust-ban megvalósított könyvtár systemd-értesítésekhez, socket-aktiváláshoz, jelzéselfogáshoz, elegáns kiürítéshez és helyben történő forrócseréhez.

Nincs `libsystemd` C-függősége, és támogatja a `Type=notify`, valamint az `ExecReload=kill -HUP $MAINPID` üzemeltetési módot, így a `/opt/bin` alatt atomikusan kicserélt bináris után a szolgáltatás a `$MAINPID` elvesztése nélkül biztonságosan kiürítheti a folyamatban lévő kéréseket, és helyben átválthat az új képre.

## Jellemzők

- Platformfüggetlen absztrakciós jellemző: a `GracefulReload` egységesen befogadja a jeleket, az állapotértesítéseket, a figyelőleírókat és a helyben történő forrócserét; Linuxon a `LinuxReload` használatos, más platformokon alapértelmezés szerint a `WarnReload` figyelmeztetést ír ki és kihagyja a műveletet, később pedig igény szerint új implementációk köthetők be.
- Tiszta Rust `sd_notify`: támogatja a hagyományos elérési utakat és a Linux absztrakt socketeket (`@` előtaggal); ha a `NOTIFY_SOCKET` nincs beállítva, csendben `Ok(false)` értéket ad vissza.
- Teljes körű állapotértesítés: biztosítja a `notify_ready`, `notify_reloading` (`MONOTONIC_USEC` támogatásával), `notify_stopping`, `notify_status` és `notify_watchdog` hívásokat.
- Socket-aktiválás feldolgozása: ellenőrzi a `LISTEN_PID` értékét, és feldolgozza a `LISTEN_FDS` valamint a `LISTEN_FDNAMES` értékeket.
- Aszinkron, jelzésbiztonságos elfogás: elkapja a `SIGHUP` (újratöltés) és a `SIGTERM`/`SIGINT` (leállítás) jeleket; a leállítás prioritása magasabb az újratöltésnél.
- Elegáns kiürítési kapu: a `DrainGate` elutasítja a kiürítés utáni új feladatokat, megvárja az összes `DrainGuard` felszabadulását, vagy időtúllépést ad vissza; rendelkezésre állnak a `reload_with_drain` és a `shutdown_with_drain` összehangoló metódusok.
- Helyben történő forrócsere: az `reexec` Unix alatt az `execve` segítségével helyben betölti az új binárist, és megtartja a folyamat PID-jét; hiba esetén automatikusan visszaállítja a kaput, és készenlétet jelent.

## Interfész

- `GracefulReload`, `LinuxReload` (csak Linuxon), `WarnReload`, `PlatformReload`, `platform()`: platformfüggetlen elegáns újraindítási jellemző és alapértelmezett példány.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: systemd-értesítési üzenetek küldése.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: az örökölt figyelőleírók feldolgozása.
- `install()`, `poll()`, `take()`, `clear()`: a `Signal::Reload` / `Signal::Shutdown` regisztrálása és fogyasztása.
- `DrainGate`, `DrainGuard`: az új feladatok beengedésének és a kiürítési várakozásnak a szabályozása.
- `reexec(bin_path, arg_li)`: a célfájl létezésének ellenőrzése után helyben végrehajtja az új binárist.

## Használati bemutató

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Az aktuális platform elegáns újraindítási implementációjának lekérése (Linuxon systemd engedélyezve, a többi platformon figyelmeztetéses visszaesés)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Jelzés alapján elegáns újratöltés vagy leállítási kiürítés végrehajtása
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
