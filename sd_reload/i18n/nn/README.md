# sd_reload

Eit bibliotek implementert i rein Rust for systemd-varsling, sokkelaktivering, signalfangst, elegant tøming og varmbyte på staden.

Ingen C-avhengigheit til `libsystemd`. Det er tilpassa driftsmodusane `Type=notify` og `ExecReload=kill -HUP $MAINPID`, slik at tenesta, etter at binærfila i `/opt/bin` er bytt ut atomisk, trygt kan tømme førespurnader som er i gang og byte til det nye bildet på staden utan å miste `$MAINPID`.

## Eigenskapar

- Plattformuavhengig abstraksjonstrait: `GracefulReload` innkapslar signal, statusvarsling, lyttarbeskrivarar og varmbyte på staden i eitt. Linux brukar `LinuxReload`, medan andre plattformer standardmessig brukar `WarnReload` til å skrive ut åtvaringar og hoppe over operasjonen. Seinare kan nye implementasjonar koplast til etter behov.
- Rein Rust-implementasjon av `sd_notify`: Støttar vanlege stiar og Linux-abstrakte sokklar (med prefikset `@`). Dersom `NOTIFY_SOCKET` ikkje er sett, returnerer han stille `Ok(false)`.
- Fullstendig statusvarsling: Tilbyr `notify_ready`, `notify_reloading` (inkludert `MONOTONIC_USEC`), `notify_stopping`, `notify_status` og `notify_watchdog`.
- Analyse av sokkelaktivering: Verifiserer `LISTEN_PID` og analyserer `LISTEN_FDS` og `LISTEN_FDNAMES`.
- Trygg asynkron signalfangst: Fangar `SIGHUP` (omlasting) og `SIGTERM`/`SIGINT` (nedstenging). Nedstenging har høgare prioritet enn omlasting.
- Styring av elegant tøming: `DrainGate` avslår nye oppgåver etter at tøminga er starta og ventar til alle `DrainGuard`-instansane er frigjevne, eller returnerer ein timeout. Tilbyr orkestreringsmetodane `reload_with_drain` og `shutdown_with_drain`.
- Varmbyte på staden: `reexec` lastar den nye binærfila på staden med `execve` på Unix og held på prosess-PID-en. Ved feil blir styringa automatisk tilbakestilt, og statusen som klar blir rapportert.

## Grensesnitt

- `GracefulReload`, `LinuxReload` (berre Linux), `WarnReload`, `PlatformReload`, `platform()`: Plattformuavhengig trait for elegant omstart og standardinstans.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: Sender systemd-varslingsmeldingar.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: Analyserer dei arva lyttarbeskrivarane.
- `install()`, `poll()`, `take()`, `clear()`: Registrerer og konsumerer `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard`: Styrer opptak av nye oppgåver og venting på tøming.
- `reexec(bin_path, arg_li)`: Verifiserer at målfilen finst, og køyrer deretter den nye binærfila på staden.

## Brukardøme

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Hentar implementasjonen for elegant omstart på den noverande plattforma (Linux aktiverer systemd, medan dei andre plattformene fell tilbake til åtvaringar)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Utfører elegant omlasting eller tøming ved nedstenging etter signalet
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
