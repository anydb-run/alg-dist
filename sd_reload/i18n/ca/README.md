# sd_reload

Biblioteca implementada íntegrament en Rust per a notificacions systemd, activació per sòcol, captura de senyals, buidatge elegant i substitució en calent sobre la marxa.

Zero dependències C de `libsystemd`; compatible amb els modes operatius `Type=notify` i `ExecReload=kill -HUP $MAINPID`, de manera que, un cop substituït atòmicament el binari a `/opt/bin`, el servei pot buidar de manera segura les peticions en curs i canviar a la nova imatge sobre la marxa sense perdre `$MAINPID`.

## Característiques

- Característica d'abstracció multiplataforma: `GracefulReload` encapsula de manera unificada els senyals, les notificacions d'estat, els descriptors d'escolta i la substitució en calent sobre la marxa; Linux utilitza `LinuxReload`, mentre que les altres plataformes fan servir per defecte `WarnReload` per emetre un avís i ometre l'operació, amb possibilitat d'incorporar-ne noves implementacions segons calgui.
- `sd_notify` purament en Rust: admet tant rutes normals com sòcols abstractes de Linux (amb prefix `@`); si no s'ha configurat `NOTIFY_SOCKET`, retorna silenciosament `Ok(false)`.
- Notificacions d'estat completes: ofereix `notify_ready`, `notify_reloading` (amb `MONOTONIC_USEC`), `notify_stopping`, `notify_status` i `notify_watchdog`.
- Anàlisi de l'activació per sòcol: valida `LISTEN_PID` i analitza `LISTEN_FDS` i `LISTEN_FDNAMES`.
- Captura de senyals segura i asíncrona: captura `SIGHUP` (recàrrega) i `SIGTERM`/`SIGINT` (aturada); l'aturada té prioritat sobre la recàrrega.
- Control de buidatge elegant: `DrainGate` rebutja noves tasques després d'iniciar el buidatge i espera que tots els `DrainGuard` es lliurin o retorna un error de temps esgotat; ofereix els mètodes d'orquestració `reload_with_drain` i `shutdown_with_drain`.
- Substitució en calent sobre la marxa: `reexec` carrega sobre la marxa un nou binari mitjançant `execve` a Unix i conserva el PID del procés; en cas de fallida, restableix automàticament el control de buidatge i informa que està llest.

## Interfícies

- `GracefulReload`, `LinuxReload` (només Linux), `WarnReload`, `PlatformReload` i `platform()`: característiques multiplataforma per a un reinici elegant i instància per defecte.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)` i `notify_watchdog()`: envien missatges de notificació a systemd.
- `listen_fd_li()` i `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: analitzen els descriptors d'escolta heretats.
- `install()`, `poll()`, `take()` i `clear()`: registren i consumeixen `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate` i `DrainGuard`: controlen l'admissió de noves tasques i l'espera durant el buidatge.
- `reexec(bin_path, arg_li)`: comprova que el fitxer de destinació existeixi i executa sobre la marxa el nou binari.

## Exemple d'ús

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Obtenir la implementació de reinici elegant de la plataforma actual (activa systemd a Linux i retrocedeix a un avís a la resta de plataformes)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Executar una recàrrega elegant o un buidatge d'aturada segons el senyal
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
