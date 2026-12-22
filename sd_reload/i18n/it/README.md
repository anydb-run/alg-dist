# sd_reload

Libreria interamente in Rust per notifiche systemd, attivazione tramite socket, cattura di segnali, svuotamento elegante e hot-replacement in loco.

Nessuna dipendenza C da `libsystemd`; supporta i pattern operativi `Type=notify` e `ExecReload=kill -HUP $MAINPID`, consentendo al servizio, dopo una sostituzione atomica del binario in `/opt/bin`, di svuotare in sicurezza le richieste in sospeso e passare in loco alla nuova immagine senza perdere `$MAINPID`.

## Caratteristiche

- Trait di astrazione cross-platform: `GracefulReload` incapsula in modo unificato segnali, notifiche di stato, descrittori di ascolto e hot-replacement in loco; su Linux utilizza `LinuxReload`, mentre sulle altre piattaforme impiega di default `WarnReload` per emettere un avviso e saltare l'operazione, con possibilità di integrare in futuro nuove implementazioni.
- `sd_notify` nativo in Rust: supporta percorsi normali e socket astratti Linux (prefisso `@`); se `NOTIFY_SOCKET` non è impostato, restituisce silenziosamente `Ok(false)`.
- Notifiche di stato complete: fornisce `notify_ready`, `notify_reloading` (con `MONOTONIC_USEC`), `notify_stopping`, `notify_status` e `notify_watchdog`.
- Risoluzione dell'attivazione tramite socket: convalida `LISTEN_PID` e analizza `LISTEN_FDS` e `LISTEN_FDNAMES`.
- Cattura asincrona e sicura dei segnali: cattura `SIGHUP` (ricaricamento) e `SIGTERM`/`SIGINT` (arresto); l'arresto ha priorità sul ricaricamento.
- Gate di svuotamento elegante: `DrainGate` rifiuta nuove attività dopo l'avvio dello svuotamento e attende il rilascio di tutti i `DrainGuard` oppure restituisce un timeout; fornisce i metodi di orchestrazione `reload_with_drain` e `shutdown_with_drain`.
- Hot-replacement in loco: `reexec` carica in loco il nuovo binario tramite `execve` su Unix, conservando il PID del processo; in caso di fallimento ripristina automaticamente il gate e segnala lo stato di prontezza.

## Interfacce

- `GracefulReload`, `LinuxReload` (solo Linux), `WarnReload`, `PlatformReload`, `platform()`: trait di riavvio elegante cross-platform e istanza predefinita.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: inviano messaggi di notifica a systemd.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: analizzano i descrittori di ascolto ereditati.
- `install()`, `poll()`, `take()`, `clear()`: registrano e consumano `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard`: controllano l'ammissione di nuove attività e l'attesa per lo svuotamento.
- `reexec(bin_path, arg_li)`: dopo aver verificato l'esistenza del file di destinazione, esegue in loco il nuovo binario.

## Esempio d'uso

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Ottiene l'implementazione per il riavvio elegante della piattaforma corrente (su Linux attiva systemd, sulle altre piattaforme passa a un avviso di fallback)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Esegue una ricarica elegante o lo svuotamento per arresto in base al segnale ricevuto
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
