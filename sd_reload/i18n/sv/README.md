# sd_reload

Ett bibliotek i ren Rust för systemd-notiser, sokkelaktivering, signalfångst, elegant urladdning och hetbyte på plats.

Noll C-beroenden av `libsystemd`, anpassat för driftslägena `Type=notify` och `ExecReload=kill -HUP $MAINPID`, vilket gör att tjänsten efter ett atomärt utbyte av binärfilen i `/opt/bin` säkert kan urladda pågående anrop utan att förlora `$MAINPID` och byta till den nya bilden på plats.

## Funktioner

- Plattformsoberoende abstraktion: `GracefulReload` kapslar enhetligt in signaler, statusnotiser, lyssnarbeskrivare och hetbyte på plats; Linux använder `LinuxReload`, medan andra plattformar som standard använder `WarnReload` för att skriva ut en varning och hoppa över operationen, med möjlighet att senare ansluta nya implementationer vid behov.
- Ren Rust-implementation av `sd_notify`: stöder vanliga sökvägar och Linux abstrakta soklar (prefixet `@`), och returnerar tyst `Ok(false)` om `NOTIFY_SOCKET` inte är inställt.
- Fullständiga statusnotiser: tillhandahåller `notify_ready`, `notify_reloading` (inklusive `MONOTONIC_USEC`), `notify_stopping`, `notify_status` och `notify_watchdog`.
- Analys av sokkelaktivering: validerar `LISTEN_PID` och analyserar `LISTEN_FDS` och `LISTEN_FDNAMES`.
- Asynkron och säkert signalfångst: fångar `SIGHUP` (omladdning) samt `SIGTERM`/`SIGINT` (nedstängning); nedstängning har högre prioritet än omladdning.
- Styrning av elegant urladdning: `DrainGate` nekar nya uppgifter efter att urladdningen inletts och väntar tills alla `DrainGuard` har släppts eller tills en timeout inträffar; tillhandahåller metoderna `reload_with_drain` och `shutdown_with_drain` för orkestrering.
- Hetbyte på plats: `reexec` använder `execve` på Unix för att ladda en ny binärfil på plats och behålla processens PID; vid misslyckande återställs styrningen automatiskt och statusen rapporteras som redo.

## Gränssnitt

- `GracefulReload`, `LinuxReload` (endast Linux), `WarnReload`, `PlatformReload`, `platform()`: plattformsoberoende funktioner för elegant omstart samt standardinstanser.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: skickar systemd-notismeddelanden.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: analyserar ärvda lyssnarbeskrivare.
- `install()`, `poll()`, `take()`, `clear()`: registrerar och konsumerar `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard`: styr tillträdet till nya uppgifter och väntan på urladdning.
- `reexec(bin_path, arg_li)`: verifierar att målfilen finns och kör sedan den nya binärfilen på plats.

## Exempel på användning

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Hämta den plattformsspecifika implementationen för elegant omstart (aktiverar systemd på Linux, med varning och fallback på andra plattformar)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Utför en elegant omladdning eller nedstängning med urladdning baserat på signal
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
