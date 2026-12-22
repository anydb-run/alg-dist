# sd_reload

O bibliotecă implementată integral în Rust pentru notificări systemd, activare prin socket, capturare de semnale, golire elegantă și reîncărcare la cald pe loc.

Fără dependențe C de `libsystemd`, compatibilă cu modurile operaționale `Type=notify` și `ExecReload=kill -HUP $MAINPID`, permițând serviciului, după înlocuirea atomică a binarului din `/opt/bin`, să golească în siguranță cererile în curs și să comute pe loc la noua imagine, fără a pierde `$MAINPID`.

## Caracteristici

- Trăsături de abstractizare multiplatformă: `GracefulReload` încapsulează unitar semnalele, notificările de stare, descriptorii de ascultare și reîncărcarea la cald pe loc; pe Linux se folosește `LinuxReload`, iar pe celelalte platforme se utilizează implicit `WarnReload` pentru a emite avertismente și a omite procesul, permițând ulterior integrarea unor noi implementări după caz.
- `sd_notify` pur Rust: acceptă atât căi obișnuite, cât și socket-uri abstracte Linux (cu prefixul `@`); dacă `NOTIFY_SOCKET` nu este setat, returnează silențios `Ok(false)`.
- Notificări complete de stare: oferă `notify_ready`, `notify_reloading` (inclusiv `MONOTONIC_USEC`), `notify_stopping`, `notify_status` și `notify_watchdog`.
- Analiza activării prin socket: validează `LISTEN_PID` și analizează `LISTEN_FDS` și `LISTEN_FDNAMES`.
- Capturare sigură și asincronă a semnalelor: capturează `SIGHUP` (reîncărcare) și `SIGTERM`/`SIGINT` (oprire); oprirea are prioritate față de reîncărcare.
- Port de control pentru golirea elegantă: `DrainGate` respinge sarcinile noi după începerea golirii și așteaptă eliberarea tuturor instanțelor `DrainGuard` sau returnează o eroare de expirare; oferă metodele de orchestrare `reload_with_drain` și `shutdown_with_drain`.
- Reîncărcare la cald pe loc: `reexec` încarcă pe loc noul binar pe Unix prin `execve`, păstrând PID-ul procesului; în caz de eșec, restabilește automat portul de control și raportează starea de gata.

## Interfețe

- `GracefulReload`, `LinuxReload` (doar Linux), `WarnReload`, `PlatformReload`, `platform()`: trăsături de repornire elegantă multiplatformă și instanța implicită.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: trimite mesaje de notificare systemd.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: analizează descriptorii de ascultare moșteniți.
- `install()`, `poll()`, `take()`, `clear()`: înregistrează și consumă `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard`: controlează admiterea sarcinilor noi și așteptarea finalizării golirii.
- `reexec(bin_path, arg_li)`: execută pe loc noul binar după ce verifică existența fișierului țintă.

## Exemplu de utilizare

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Obține implementarea de repornire elegantă pentru platforma curentă (pe Linux se activează systemd, pe celelalte platforme se revine la avertismente)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Execută o reîncărcare elegantă sau o golire la oprire în funcție de semnal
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
