# sd_reload

Knjižnica v čistem Rustu za obveščanje systemd, aktivacijo vtičnic, zajemanje signalov, elegantno izpraznitev in vročo zamenjavo na mestu.

Brez odvisnosti od C-kode `libsystemd`, prilagojena načinoma upravljanja `Type=notify` in `ExecReload=kill -HUP $MAINPID`; omogoča, da storitev po atomični zamenjavi binarne datoteke v `/opt/bin` varno izprazni tekoče zahtevke in na mestu preklopi na novo sliko, ne da bi izgubila `$MAINPID`.

## Značilnosti

- Večplatformna abstraktna značilnost: `GracefulReload` enovito zajema signale, obveščanje o stanju, deskriptorje poslušanja in vročo zamenjavo na mestu; Linux uporablja `LinuxReload`, ostale platforme pa privzeto uporabljajo `WarnReload` za izpis opozorila in izpustitev postopka, nove izvedbe pa je mogoče po potrebi pozneje povezniti.
- `sd_notify` v čistem Rustu: podpira običajne poti in Linuxove abstraktne vtičnice (prefiks `@`); če `NOTIFY_SOCKET` ni nastavljen, mirno vrne `Ok(false)`.
- Popolno obveščanje o stanju: zagotavlja `notify_ready`, `notify_reloading` (vključno z `MONOTONIC_USEC`), `notify_stopping`, `notify_status` in `notify_watchdog`.
- Razčlenjevanje aktivacije vtičnic: preverjanje `LISTEN_PID` ter razčlenjevanje `LISTEN_FDS` in `LISTEN_FDNAMES`.
- Asinhrono varno zajemanje signalov: zajemanje `SIGHUP` (ponovno nalaganje) in `SIGTERM`/`SIGINT` (ustavitev); izklop ima prednost pred ponovnim nalaganjem.
- Vrata za elegantno izpraznitev: `DrainGate` zavrne nove naloge po začetku izpraznitve in čaka, da se sprosti vsi `DrainGuard` ali da potekanje časa; zagotavlja metodi za usklajevanje `reload_with_drain` in `shutdown_with_drain`.
- Vroča zamenjava na mestu: `reexec` na Unixu s pomočjo `execve` na mestu naloži novo binarno datoteko in ohrani PID procesa; ob neuspehu samodejno obnovi vrata in sporoči pripravljenost.

## Vmesniki

- `GracefulReload`, `LinuxReload` (samo Linux), `WarnReload`, `PlatformReload`, `platform()`: večplatformna značilnost elegantnega ponovnega zagona in privzeta instanca.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: pošiljanje sporočil za obveščanje systemd.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: razčlenjevanje podedovanih deskriptorjev poslušanja.
- `install()`, `poll()`, `take()`, `clear()`: registracija in poraba `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard`: nadzor dovoljenja novih nalog in čakanje na izpraznitev.
- `reexec(bin_path, arg_li)`: po preverjanju obstoja ciljne datoteke na mestu izvrši novo binarno datoteko.

## Primer uporabe

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Pridobite izvedbo elegantnega ponovnega zagona za trenutno platformo (na Linuxu se vklopi systemd, na ostalih platformah se ob opozorilu preklopi na varno možnost)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Izvedite elegantno ponovno nalaganje ali izpraznitev ob ustavitvi glede na signal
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
