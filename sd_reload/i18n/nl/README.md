# sd_reload

Een pure Rust-bibliotheek voor systemd-notificaties, socket-activatie, signaalafhandeling, elegante afbouw en in-place hot-replacement.

Geen enkele `libsystemd`-C-afhankelijkheid; compatibel met de exploitatiemodi `Type=notify` en `ExecReload=kill -HUP $MAINPID`, waardoor een service na een atomaire vervanging van de binary in `/opt/bin` inkomende verzoeken veilig kan afbouwen en ter plekke kan overschakelen naar de nieuwe image zonder `$MAINPID` te verliezen.

## Kenmerken

- Cross-platform abstractie: `GracefulReload` bundelt signalen, statusmeldingen, luisterdescriptors en in-place hot-replacement op een uniforme manier; op Linux wordt `LinuxReload` gebruikt, terwijl andere platforms standaard `WarnReload` gebruiken om een waarschuwing af te geven en over te slaan, en nieuwe implementaties later naar behoefte kunnen worden aangesloten.
- Pure Rust `sd_notify`: ondersteunt zowel gewone paden als Linux-abstractesockets (met `@`-prefix); als `NOTIFY_SOCKET` niet is ingesteld, wordt stil `Ok(false)` geretourneerd.
- Volledige statusmeldingen: biedt `notify_ready`, `notify_reloading` (inclusief `MONOTONIC_USEC`), `notify_stopping`, `notify_status` en `notify_watchdog`.
- Analyse van socket-activatie: valideert `LISTEN_PID` en parseert `LISTEN_FDS` en `LISTEN_FDNAMES`.
- Asynchrone, signaalveilige afhandeling: vangt `SIGHUP` (herladen) en `SIGTERM`/`SIGINT` (stoppen) af; stoppen heeft prioriteit boven herladen.
- Sturing van elegante afbouw: `DrainGate` weigert nieuwe taken na start van de afbouw en wacht tot alle `DrainGuard`-instanties zijn vrijgegeven of tot de time-out verstrijkt; biedt de orkestratiemethoden `reload_with_drain` en `shutdown_with_drain`.
- In-place hot-replacement: `reexec` laadt op Unix via `execve` de nieuwe binary ter plekke en behoudt de PID van het proces; bij een mislukking wordt de gate automatisch hersteld en wordt de gereedheid gemeld.

## Interfaces

- `GracefulReload`, `LinuxReload` (alleen Linux), `WarnReload`, `PlatformReload`, `platform()`: cross-platform kenmerken voor een elegante herstart en de standaandinstantie.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: verzendt systemd-notificatieberichten.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: parseert de overgeërfde luisterdescriptors.
- `install()`, `poll()`, `take()`, `clear()`: registreert en verwerkt `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard`: stuurt de toelating van nieuwe taken en het wachten op afbouw.
- `reexec(bin_path, arg_li)`: controleert of het doelbestand bestaat en voert vervolgens de nieuwe binary ter plekke uit.

## Gebruiksvoorbeeld

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Verkrijg de implementatie voor een elegante herstart op het huidige platform (systemd ingeschakeld op Linux, op andere platforms waarschuwing en terugval)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Voer op basis van signalen een elegante herladen of een afbouw-afsluiting uit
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
