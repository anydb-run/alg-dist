# sd_reload

Knihovna v čistém Rustu pro notifikace systemd, aktivaci soketů, zachycování signálů, elegantní vyprazdňování a hotové přepnutí na místě.

Žádná závislost na C knihovně `libsystemd`, kompatibilní s provozními režimy `Type=notify` a `ExecReload=kill -HUP $MAINPID`. Po atomární výměně binárky v `/opt/bin` lze bezpečně vyprázdnit rozpracované požadavky a na místě přepnout na nový obraz, aniž by se ztratil `$MAINPID`.

## Funkce

- Platformově nezávislá abstrakce: `GracefulReload` jednotně obaluje signály, notifikace stavu, popisovače poslouchání a hotové přepnutí na místě. Na Linuxu se používá `LinuxReload`, na ostatních platformách výchozí implementace `WarnReload` vypíše upozornění a kroky přeskočí; v budoucnu lze připojit další implementace podle potřeby.
- `sd_notify` v čistém Rustu: podporuje běžné cesty i abstraktní sokety Linuxu (prefix `@`). Pokud není nastavena proměnná `NOTIFY_SOCKET`, tiše vrátí `Ok(false)`.
- Kompletní notifikace stavu: nabízí `notify_ready`, `notify_reloading` (včetně `MONOTONIC_USEC`), `notify_stopping`, `notify_status` a `notify_watchdog`.
- Analýza aktivace soketů: ověřuje `LISTEN_PID` a analyzuje `LISTEN_FDS` a `LISTEN_FDNAMES`.
- Asynchronní bezpečné zachycování signálů: zachycuje `SIGHUP` (znovunačtení) a `SIGTERM`/`SIGINT` (ukončení); ukončení má přednost před znovunačtením.
- Brána pro elegantní vyprazdňování: `DrainGate` odmítá nové úlohy po zahájení vyprazdňování, čeká na uvolnění všech `DrainGuard` nebo vrátí překročení časového limitu; poskytuje koordinační metody `reload_with_drain` a `shutdown_with_drain`.
- Hotové přepnutí na místě: `reexec` na Unixu pomocí `execve` načte novou binárku přímo na místě a zachová PID procesu. Při selhání automaticky obnoví bránu a oznámí připravenost.

## Rozhraní

- `GracefulReload`, `LinuxReload` (pouze Linux), `WarnReload`, `PlatformReload`, `platform()`: platformově nezávislé funkce pro elegantní restart a výchozí instance.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: odesílají zprávy notifikací systemd.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: analyzují zděděné popisovače poslouchání.
- `install()`, `poll()`, `take()`, `clear()`: registrují a zpracovávají `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard`: řídí přijímání nových úloh a čekání na vyprazdňování.
- `reexec(bin_path, arg_li)`: po ověření existence cílového souboru spustí novou binárku přímo na místě.

## Ukázka použití

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Získá implementaci elegantního restartu pro aktuální platformu (na Linuxu se zapne systemd, na ostatních platformách se vypíše upozornění a použije se rezervní režim)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Podle signálu provede elegantní znovunačtení nebo vyprazdňování při ukončení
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
