# sd_reload

Biblioteca en Rust puro para notificaciones de systemd, activación por sockets, captura de señales, vaciado elegante y reemplazo en caliente sobre la marcha.

Cero dependencias C de `libsystemd`, compatible con los modos de operación `Type=notify` y `ExecReload=kill -HUP $MAINPID`, lo que permite que el servicio, tras reemplazar de forma atómica el binario en `/opt/bin`, vacíe con seguridad las solicitudes en curso y cambie a la nueva imagen sobre la marcha sin perder `$MAINPID`.

## Características

- Rasgo de abstracción multiplataforma: `GracefulReload` encapsula de forma unificada las señales, las notificaciones de estado, los descriptores de escucha y el reemplazo en caliente sobre la marcha; Linux utiliza `LinuxReload`, mientras que las demás plataformas emplean por defecto `WarnReload` para emitir una advertencia y omitir la acción, pudiendo integrar nuevas implementaciones según sea necesario.
- `sd_notify` en Rust puro: admite rutas normales y sockets abstractos de Linux (prefijo `@`); si no se ha establecido `NOTIFY_SOCKET`, devuelve silenciosamente `Ok(false)`.
- Notificaciones de estado completas: ofrece `notify_ready`, `notify_reloading` (incluido `MONOTONIC_USEC`), `notify_stopping`, `notify_status` y `notify_watchdog`.
- Análisis de la activación por sockets: valida `LISTEN_PID` y analiza `LISTEN_FDS` y `LISTEN_FDNAMES`.
- Captura asíncrona y segura de señales: captura `SIGHUP` (recarga) y `SIGTERM`/`SIGINT` (apagado); el apagado tiene prioridad sobre la recarga.
- Control de vaciado elegante: `DrainGate` rechaza las nuevas tareas tras iniciar el vaciado y espera a que se liberen todos los `DrainGuard` o devuelve un error por tiempo de espera agotado; proporciona los métodos de coordinación `reload_with_drain` y `shutdown_with_drain`.
- Reemplazo en caliente sobre la marcha: `reexec` carga el nuevo binario sobre la marcha en Unix mediante `execve` y conserva el PID del proceso; en caso de fallo, restablece automáticamente el control de vaciado e informa de que ha vuelto a estar listo.

## Interfaz

- `GracefulReload`, `LinuxReload` (solo Linux), `WarnReload`, `PlatformReload`, `platform()`: rasgo multiplataforma de reinicio elegante e instancia por defecto.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: envían mensajes de notificación a systemd.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: analizan los descriptores de escucha heredados.
- `install()`, `poll()`, `take()`, `clear()`: registran y consumen `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard`: controlan la admisión de nuevas tareas y la espera durante el vaciado.
- `reexec(bin_path, arg_li)`: verifica que el archivo de destino exista y ejecuta el nuevo binario sobre la marcha.

## Ejemplo de uso

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Obtiene la implementación de reinicio elegante de la plataforma actual (activa systemd en Linux y, en el resto de plataformas, emite una advertencia y retrocede)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Ejecuta una recarga elegante o un vaciado de apagado según la señal recibida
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
