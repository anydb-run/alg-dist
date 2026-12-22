# sd_reload

Knjižnica u čistom Rustu za systemd obavijesti, aktivaciju soketa, hvatanje signala, elegantno pražnjenje i zamjenu na licu mjesta.

Bez ovisnosti o C biblioteci `libsystemd`, prilagođeno načinima rada `Type=notify` i `ExecReload=kill -HUP $MAINPID`; nakon atomske zamjene binarne datoteke u `/opt/bin` servis može bez gubitka `$MAINPID` sigurno isprazniti zahtjeve u tijeku i na licu mjesta prebaciti na novu sliku.

## Značajke

- Apstrakcija značajki za više platformi: `GracefulReload` objedinjuje signale, obavijesti o stanju, deskriptore za praćenje i zamjenu na licu mjesta; na Linuxu koristi se `LinuxReload`, dok se na ostalim platformama zadano koristi `WarnReload` koji ispisuje upozorenje i izostavlja postupak, a kasnije se mogu dodati nove implementacije prema potrebi.
- `sd_notify` u čistom Rustu: podržani su obični putovi i Linuxovi apstraktni soketi (s prefiksom `@`), a kada `NOTIFY_SOCKET` nije postavljen, tiho vraća `Ok(false)`.
- Potpune obavijesti o stanju: dostupni su `notify_ready`, `notify_reloading` (uključujući `MONOTONIC_USEC`), `notify_stopping`, `notify_status` i `notify_watchdog`.
- Analiza aktivacije soketa: provjerava se `LISTEN_PID` te analiziraju `LISTEN_FDS` i `LISTEN_FDNAMES`.
- Asinkrono i sigurno hvatanje signala: hvataju se `SIGHUP` (ponovno učitavanje) te `SIGTERM`/`SIGINT` (zaustavljanje), pri čemu zaustavljanje ima viši prioritet od ponovnog učitavanja.
- Kontrola elegantnog pražnjenja: `DrainGate` odbija nove zadatke nakon pokretanja pražnjenja i čeka da se svi `DrainGuard` oslobode ili istekne vrijeme čekanja; dostupne su metode za koordinaciju `reload_with_drain` i `shutdown_with_drain`.
- Zamjena na licu mjesta: `reexec` na sustavima Unix putem `execve` učitava novu binarnu datoteku na licu mjesta i zadržava PID procesa; u slučaju neuspjeha automatski vraća kontrolu pražnjenja i prijavljuje spremnost.

## Sučelja

- `GracefulReload`, `LinuxReload` (samo Linux), `WarnReload`, `PlatformReload` i `platform()`: značajke elegantnog ponovnog pokretanja za više platformi te zadani primjerak.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)` i `notify_watchdog()`: šalju poruke obavijesti sustavu systemd.
- `listen_fd_li()` i `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: analiziraju naslijeđene deskriptore za praćenje.
- `install()`, `poll()`, `take()` i `clear()`: registriraju i obrađuju `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate` i `DrainGuard`: kontroliraju dopuštenje novih zadataka i čekanje na dovršetak pražnjenja.
- `reexec(bin_path, arg_li)`: provjerava postoji li ciljna datoteka, a zatim na licu mjesta izvršava novu binarnu datoteku.

## Primjer uporabe

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Dobivanje implementacije elegantnog ponovnog pokretanja za trenutačnu platformu (na Linuxu se uključuje systemd, a na ostalim platformama prelazi se na upozorenje)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Izvršavanje elegantnog ponovnog učitavanja ili zaustavljanja s pražnjenjem prema signalu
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
