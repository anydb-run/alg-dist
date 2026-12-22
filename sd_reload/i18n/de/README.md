# sd_reload

Pure-Rust-Bibliothek für systemd-Benachrichtigungen, Socket-Aktivierung, Signal-Erfassung, kontrollierte Drainage und Hot-Replace am selben Ort.

Keine `libsystemd`-C-Abhängigkeit, kompatibel mit dem Betriebsmodell `Type=notify` und `ExecReload=kill -HUP $MAINPID`, sodass der Service nach einem atomaren Binärtausweis in `/opt/bin` anstehende Anfragen sicher leeren und das neue Abbild am selben Ort aktivieren kann, ohne `$MAINPID` zu verlieren.

## Merkmale

- Plattformsübergreifendes Abstraktions-Feature: `GracefulReload` kapselt Signale, Zustandsbenachrichtigungen, Listen-Deskriptoren und Hot-Replace am selben Ort zentral; Linux nutzt `LinuxReload`, andere Plattformen verwenden standardmäßig `WarnReload`, das eine Warnung ausgibt und überspringt – neue Implementierungen können bei Bedarf angebunden werden.
- Pure-Rust-`sd_notify`: unterstützt reguläre Pfade und Linux-Abschluss-Sockets (`@`-Präfix); wird `NOTIFY_SOCKET` nicht gesetzt, kehrt die Funktion still `Ok(false)` zurück.
- Vollständige Zustandsbenachrichtigungen: bereitstellt `notify_ready`, `notify_reloading` (mit `MONOTONIC_USEC`), `notify_stopping`, `notify_status` und `notify_watchdog`.
- Socket-Aktivierungs-Auswertung: validiert `LISTEN_PID` und parst `LISTEN_FDS` sowie `LISTEN_FDNAMES`.
- Asynchrone signal-sichere Erfassung: fängt `SIGHUP` (Neuladen) sowie `SIGTERM`/`SIGINT` (Herunterfahren) ab; Herunterfahren hat Vorrang vor Neuladen.
- Kontrollierte Drainage-Schaltlogik: `DrainGate` lehnt neue Aufgaben nach der Drainage ab und wartet, bis alle `DrainGuard`-Instanzen freigegeben sind, oder liefert ein Timeout; stellt die Orchestrierungsmethoden `reload_with_drain` und `shutdown_with_drain` bereit。
- Hot-Replace am selben Ort: `reexec` lädt auf Unix über `execve` das neue Binär an derselben Stelle und erhält die Prozess-PID; bei Fehlschlag wird die Schaltlogik automatisch wiederhergestellt und der Bereitschaftszustand gemeldet。

## Schnittstelle

- `GracefulReload`, `LinuxReload` (nur Linux), `WarnReload`, `PlatformReload`, `platform()`: plattformsübergreifendes Neustart-Feature und Standardinstanz。
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: senden systemd-Benachrichtigungsnachrichten。
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: auswerten geerbte Listen-Deskriptoren。
- `install()`, `poll()`, `take()`, `clear()`: registrieren und verarbeiten `Signal::Reload` / `Signal::Shutdown`。
- `DrainGate`, `DrainGuard`: steuern die Zulassung neuer Aufgaben und das Abwarten der Drainage。
- `reexec(bin_path, arg_li)`: prüft das Vorhandensein der Zieldatei und führt das neue Binär am selben Ort aus。

## Verwendungsdemo

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Implementierung des kontrollierten Neustarts für die aktuelle Plattform abrufen (Linux aktiviert systemd, andere Plattformen fügen eine Warnung und fallen zurück)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Kontrolliertes Neuladen oder Herunterfahren mit Drainage je nach Signal ausführen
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
