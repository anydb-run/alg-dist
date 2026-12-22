# sd_reload

Bibliotek implementeret udelukkende i Rust til systemd-notifikationer, sokkelaktivering, signalfangst, elegant udtømning og in-place varmeskift.

Ingen C-afhængighed af `libsystemd`. Understøtter driftsmodellerne `Type=notify` og `ExecReload=kill -HUP $MAINPID`, så en tjeneste efter atomær udskiftning af binærfilen i `/opt/bin` kan sikkert udtømme igangværende anmodninger uden at miste `$MAINPID` og skifte til det nye image in place.

## Funktioner

- Plattformuafhængige abstraktioner: `GracefulReload` samler signalfangst, statusnotifikationer, lytterbeskrivere og in-place varmeskift i én enhed; Linux bruger `LinuxReload`, mens andre platforme som standard bruger `WarnReload` til at udskrive en advarsel og springe over. Nye implementeringer kan tilføjes efter behov.
- Ren Rust-implementation af `sd_notify`: understøtter almindelige stier og Linux-abstract sockets (med `@`-præfiks). Hvis `NOTIFY_SOCKET` ikke er indstillet, returneres roligt `Ok(false)`.
- Fuld statusnotifikation: tilbyder `notify_ready`, `notify_reloading` (inkl. `MONOTONIC_USEC`), `notify_stopping`, `notify_status` og `notify_watchdog`.
- Analyse af sokkelaktivering: validerer `LISTEN_PID` og analyserer `LISTEN_FDS` og `LISTEN_FDNAMES`.
- Asynkron og signal-sikker signalfangst: fanger `SIGHUP` (genindlæsning) og `SIGTERM`/`SIGINT` (nedlukning). Nedlukning har højere prioritet end genindlæsning.
- Styring af elegant udtømning: `DrainGate` afviser nye opgaver efter udtømning er indledt og venter, indtil alle `DrainGuard`-instanser er frigivet eller timeout indtræffer. Tilbyder `reload_with_drain` og `shutdown_with_drain` som orkestreringsmetoder.
- In-place varmeskift: `reexec` indlæser en ny binær fil in place via `execve` på Unix og bevarer processens PID. Ved fejl gendøres styringen automatisk, og klarstatus rapporteres.

## Grænseflader

- `GracefulReload`, `LinuxReload` (kun Linux), `WarnReload`, `PlatformReload`, `platform()`: platformuafhængige funktioner til elegant genstart samt standardinstanser.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: sender systemd-notifikationsmeddelelser.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: analyserer arvede lytterbeskrivere.
- `install()`, `poll()`, `take()`, `clear()`: registrerer og håndterer `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard`: styrer adgangen til nye opgaver og ventetiden under udtømning.
- `reexec(bin_path, arg_li)`: kontrollerer, at målfilen findes, og eksekverer derefter den nye binær fil in place.

## Eksempel på brug

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Hent den platformuafhængige implementering til elegant genstart (systemd aktiveres på Linux, de øvrige platforme falder tilbage på advarsel)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Udfør elegant genindlæsning eller nedlukning med udtømning baseret på signalet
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
