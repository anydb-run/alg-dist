# sd_reload

Knižnica v čistom Ruste pre notifikácie systemd, aktiváciu soketov, zachytávanie signálov, elegantné vyprázdnenie a horúce nahradzenie na mieste.

Žiadna závislosť na C knižnici `libsystemd`, kompatibilné s prevádzkovým režimom `Type=notify` a `ExecReload=kill -HUP $MAINPID`; služba tak po atómovom nahradení binárneho súboru v `/opt/bin` bezpečne vyprázdni bežiace požiadavky a na mieste prepne na nový obraz bez straty `$MAINPID`.

## Vlastnosti

- Abstraktný trait pre viacero platforiem: `GracefulReload` jednotne zahŕňa signály, notifikácie o stave, popisovače pripojenia a horúce nahradzenie na mieste; Linux používa `LinuxReload`, iné platformy predvolene `WarnReload`, ktorý vypíše varovanie a preskočí; neskôr sa dajú podľa potreby pripojiť nové implementácie.
- Čistý Rust `sd_notify`: podporuje bežné cesty aj abstraktné sokety Linuxu (predpona `@`); ak nie je nastavené `NOTIFY_SOCKET`, ticho vráti `Ok(false)`.
- Úplné notifikácie o stave: poskytuje `notify_ready`, `notify_reloading` (vrátane `MONOTONIC_USEC`), `notify_stopping`, `notify_status` a `notify_watchdog`.
- Analýza aktivácie soketov: overí `LISTEN_PID` a parsuje `LISTEN_FDS` a `LISTEN_FDNAMES`.
- Asynchrónne bezpečné zachytenie signálov: zachytáva `SIGHUP` (prenačítanie) a `SIGTERM`/`SIGINT` (zastavenie); vyp
- Elegantné vyprázdňovacie bránenie: `DrainGate` odmieta nové úlohy po spustení vyprázdňovania a čaká, kým všetky `DrainGuard` uvoľnia alebo kým nedojde k prekročeniu časového limitu; poskytuje metódy koordinácie `reload_with_drain` a `shutdown_with_drain`.
- Horúca výmena na mieste: `reexec` v systéme Unix pomocou `execve` načíta nový binárny súbor na mieste a zachová PID procesu; pri zlyhaní automaticky obnoví bránenie a oznámi pripravenosť.

## Rozhranie

- `GracefulReload`, `LinuxReload` (iba Linux), `WarnReload`, `PlatformReload`, `platform()`: Funkcie a predvolené inštancie pre elegantné reštartovanie naprieč platformami.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: Odosielajú notifikačné správy systemd.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: Analýza dedičných popisovačov počúvania.
- `install()`, `poll()`, `take()`, `clear()`: Registrácia a spracovanie `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard`: Riadenie prijímania nových úloh a čakania na vyprázdnenie.
- `reexec(bin_path, arg_li)`: Overenie existencie cieľového súboru a následné spustenie nového binárneho súboru na mieste.

## Ukážka použitia

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Získanie implementácie elegantného reštartovania pre aktuálnu platformu (na Linuxe sa aktivuje systemd, na ostatných platformách sa zobrazí upozornenie a použije sa núdzový postup)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Vykonanie elegantného opätovného načítania alebo vyprázdnenia pri ukončení podľa signálu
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
