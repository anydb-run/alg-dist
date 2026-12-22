# sd_reload

Bibliothèque purement Rust pour les notifications systemd, l'activation par socket, la capture de signaux, le vidage gracieux et le remplacement à chaud sur place.

Aucune dépendance C à `libsystemd`, compatible avec les modes d'exploitation `Type=notify` et `ExecReload=kill -HUP $MAINPID`, permettant au service de vidanger en toute sécurité les requêtes en cours et de basculer sur place vers la nouvelle image après un remplacement atomique du binaire dans `/opt/bin`, sans perte de `$MAINPID`.

## Fonctionnalités

- Abstraction multiplateforme : `GracefulReload` encapsule de manière unifiée les signaux, les notifications d'état, les descripteurs d'écoute et le remplacement à chaud sur place ; Linux utilise `LinuxReload`, tandis que les autres plateformes utilisent par défaut `WarnReload` pour émettre une alerte et passer outre, avec possibilité d'intégrer ultérieurement de nouvelles implémentations selon les besoins.
- `sd_notify` purement Rust : prend en charge les chemins classiques ainsi que les sockets abstraits Linux (préfixe `@`) ; si `NOTIFY_SOCKET` n'est pas défini, renvoie silencieusement `Ok(false)`.
- Notifications d'état complètes : fournit `notify_ready`, `notify_reloading` (avec `MONOTONIC_USEC`), `notify_stopping`, `notify_status` et `notify_watchdog`.
- Analyse de l'activation par socket : valide `LISTEN_PID` et analyse `LISTEN_FDS` ainsi que `LISTEN_FDNAMES`.
- Capture asynchrone et sécurisée des signaux : capture `SIGHUP` (rechargement) et `SIGTERM`/`SIGINT` (arrêt) ; l'arrêt a priorité sur le rechargement.
- Contrôle du vidage gracieux : `DrainGate` refuse les nouvelles tâches une fois le vidage engagé et attend la libération de tous les `DrainGuard` ou renvoie une erreur de délai ; fournit les méthodes d'orchestration `reload_with_drain` et `shutdown_with_drain`.
- Remplacement à chaud sur place : `reexec` charge sur place le nouveau binaire via `execve` sous Unix tout en conservant le PID du processus ; en cas d'échec, il restaure automatiquement le contrôle d'accès et signale la disponibilité.

## Interfaces

- `GracefulReload`, `LinuxReload` (Linux uniquement), `WarnReload`, `PlatformReload`, `platform()` : fonctionnalités de redémarrage gracieux multiplateforme et instance par défaut.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()` : envoient des messages de notification systemd.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)` : analysent les descripteurs d'écoute hérités.
- `install()`, `poll()`, `take()`, `clear()` : enregistrent et consomment `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard` : contrôlent l'admission des nouvelles tâches et l'attente du vidage.
- `reexec(bin_path, arg_li)` : exécute sur place le nouveau binaire après vérification de l'existence du fichier cible.

## Exemple d'utilisation

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Obtenir l'implémentation de redémarrage gracieux de la plateforme actuelle (active systemd sous Linux, repli sur alerte pour les autres plateformes)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Exécuter un rechargement gracieux ou un vidage d'arrêt selon le signal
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
