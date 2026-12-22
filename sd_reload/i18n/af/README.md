# sd_reload

'n Puur Rust-implementasie van 'n biblioteek vir systemd-notifikasies, sokkelaktivering, seinopvang, elegante ontlading en ter plaatse warmvervanging.

Geen `libsystemd`-C-afhanklikhede nie; pas by `Type=notify` en die `ExecReload=kill -HUP $MAINPID`-bedryfsmodus, sodat die diens, nadat die binêre lêer in `/opt/bin` atomies vervang is, lopende versoeke veilig kan ontlad en ter plaatse na die nuwe beeld kan omskakel sonder om `$MAINPID` te verloor.

## Kenmerke

- Platformoorskrydende abstraksiekenmerk: `GracefulReload` verenig seinopvang, statusnotifikasies, luisterbeskrywers en ter plaatse warmvervanging; Linux gebruik `LinuxReload`, terwyl ander platforms standaard `WarnReload` gebruik om waarskuwings uit te gee en oor te slaan; nuwe implementasies kan later na behoefte aangesluit word.
- Puur Rust `sd_notify`: ondersteun gewone paaie en Linux-geabstraheerde sokkels (met `@`-voorvoegsel); as `NOTIFY_SOCKET` nie ingestel is nie, gee dit stilweg `Ok(false)` terug.
- Volledige statusnotifikasies: bied `notify_ready`, `notify_reloading` (insluitend `MONOTONIC_USEC`), `notify_stopping`, `notify_status` en `notify_watchdog`.
- Sokkelaktiveringsontleding: verifieer `LISTEN_PID` en ontleed `LISTEN_FDS` en `LISTEN_FDNAMES`.
- Asinchrone, seinveilige opvang: vang `SIGHUP` (herlaai) en `SIGTERM`/`SIGINT` (afsluiting) op; afsluiting het hoër prioriteit as herlaai.
- Poort vir elegante ontlading: `DrainGate` weier nuwe take nadat ontlading begin het en wag totdat alle `DrainGuard`-instansies vrygestel is of die tydperk verstryk het; bied `reload_with_drain` en `shutdown_with_drain`-orkestasie-metodes.
- Ter plaatse warmvervanging: `reexec` laai op Unix die nuwe binêre lêer ter plaatse met `execve` en behou die proses se PID; indien dit misluk, herstel dit outomaties die poort en rapporteer gereedheid.

## Interfaces

- `GracefulReload`, `LinuxReload` (slegs Linux), `WarnReload`, `PlatformReload` en `platform()`: platformoorskrydende kenmerke vir elegante herbegin en die standaardinstansie.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)` en `notify_watchdog()`: stuur systemd-notifikasiemeldings.
- `listen_fd_li()` en `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: ontleed oorgedrae luisterbeskrywers.
- `install()`, `poll()`, `take()` en `clear()`: registreer en verbruik `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate` en `DrainGuard`: beheer toegang tot nuwe take en die wagtyd vir ontlading.
- `reexec(bin_path, arg_li)`: verifieer dat die teikenvoël bestaan en voer die nuwe binêre lêer ter plaatse uit.

## Gebruiksvoorbeeld

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Verkry die elegante herbegin-implementasie vir die huidige platform (aktiveer systemd op Linux en val op ander platforms terug op waarskuwings)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Voer 'n elegante herlaai of afsluitingsontlading uit volgens die sein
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
