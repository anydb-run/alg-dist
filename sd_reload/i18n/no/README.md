# sd_reload

Et bibliotek i ren Rust for systemd-notifikasjoner, sokkelaktivering, signalfangst, elegant nedtrapping og varmbytting på stedet.

Ingen C-avhengigheter til `libsystemd`, tilpasset driftsmodusene `Type=notify` og `ExecReload=kill -HUP $MAINPID`, slik at en tjeneste trygt kan trappe ned pågående forespørsler og bytte til et nytt bilde på stedet etter en atomær utskifting av binærfilen i `/opt/bin`, uten å miste `$MAINPID`.

## Funksjoner

- Plattformuavhengig abstraksjonstrekk: `GracefulReload` samler signalfangst, statusnotifikasjoner, lyttebeskrivere og varmbytting på stedet; Linux bruker `LinuxReload`, mens andre plattformer som standard bruker `WarnReload` for å skrive ut en advarsel og hoppe over. Nye implementasjoner kan legges til etter behov.
- Ren Rust-implementasjon av `sd_notify`: Støtter vanlige stier og Linux-abstrakte sokler (prefikset `@`). Dersom `NOTIFY_SOCKET` ikke er satt, returneres `Ok(false)` stille.
- Fullstendige statusnotifikasjoner: Tilbyr `notify_ready`, `notify_reloading` (inkludert `MONOTONIC_USEC`), `notify_stopping`, `notify_status` og `notify_watchdog`.
- Analyse av sokkelaktivering: Validerer `LISTEN_PID` og analyserer `LISTEN_FDS` og `LISTEN_FDNAMES`.
- Asynkron og signal-sikker fangst: Fanger `SIGHUP` (omlastning) og `SIGTERM`/`SIGINT` (nedstengning). Nedstengning har høyere prioritet enn omlasting.
- Styring av elegant nedtrapping: `DrainGate` avslår nye oppgaver etter at nedtrappingen er innledet, og venter på at alle `DrainGuard`-instanser frigjøres eller til en timeout oppstår. Tilbyr metodene `reload_with_drain` og `shutdown_with_drain` for koordinering.
- Varmbytting på stedet: `reexec` laster en ny binærfil på stedet via `execve` på Unix og beholder prosessens PID. Ved feil gjenopprettes styringen automatisk og klarheten rapporteres.

## Grensesnitt

- `GracefulReload`, `LinuxReload` (kun Linux), `WarnReload`, `PlatformReload`, `platform()`: Plattformuavhengig trekk for elegant omstart og standardinstanser.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: Sender systemd-notifikasjonsmeldinger.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: Parser de arvede lyttebeskrivelsene.
- `install()`, `poll()`, `take()`, `clear()`: Registrerer og håndterer `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard`: Kontrollerer opptak av nye oppgaver og ventetid ved tømming.
- `reexec(bin_path, arg_li)`: Validerer at målfilen finnes, og kjører deretter den nye binærfilen på stedet.

## Brukereksempel

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Hent implementasjonen for elegant omstart på den aktuelle plattformen (systemd aktiveres på Linux, mens de øvrige plattformene varsler og går tilbake)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Utfør elegant omloading eller tømming ved nedstengning, basert på signalet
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
