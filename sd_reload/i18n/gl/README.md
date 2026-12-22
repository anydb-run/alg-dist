# sd_reload

Biblioteca escrita integramente en Rust para notificacións de systemd, activación por sockets, captura de sinais, vaciado elegante e substitución en quente no sitio.

Sen ningunha dependencia C de `libsystemd`, compatible cos modos de operación `Type=notify` e `ExecReload=kill -HUP $MAINPID`, permitindo que, tras substituír atomicamente o binario en `/opt/bin`, o servizo vacíe con seguridade as solicitudes pendentes e cambie no sitio á nova imaxe sen perder `$MAINPID`.

## Características

- Características de abstracción multiplataforma: `GracefulReload` encapsula de maneira unificada os sinais, as notificacións de estado, os descritores de escucha e a substitución en quente no sitio; en Linux úsase `LinuxReload`, mentres que noutras plataformas se emprega por defecto `WarnReload` para emitir unha advertencia e omitir a operación, podendo integrar novas implementacións segundo as necesidades.
- `sd_notify` integramente en Rust: admite rutas normais e sockets abstractos de Linux (con prefixo `@`); se `NOTIFY_SOCKET` non está establecido, retorna silenciosamente `Ok(false)`.
- Notificacións completas do estado: ofrece `notify_ready`, `notify_reloading` (incluíndo `MONOTONIC_USEC`), `notify_stopping`, `notify_status` e `notify_watchdog`.
- Análise da activación por sockets: valida `LISTEN_PID` e analiza `LISTEN_FDS` e `LISTEN_FDNAMES`.
- Captura asíncrona e segura de sinais: captura `SIGHUP` (recarga) e `SIGTERM`/`SIGINT` (apagado); a prioridade do apagado é superior á da recarga.
- Control de vaciado elegante: `DrainGate` rexeita novas tarefas despois de iniciar o vaciado e agarda a que todos os `DrainGuard` se liberen ou retorna por tempo esgotado; ofrece os métodos de orquestración `reload_with_drain` e `shutdown_with_drain`.
- Substitución en quente no sitio: `reexec` carga no sitio o novo binario mediante `execve` en Unix, conservando o PID do proceso; se falla, restablece automaticamente o control de vaciado e informa de que está listo.

## Interfazs

- `GracefulReload`, `LinuxReload` (só Linux), `WarnReload`, `PlatformReload`, `platform()`: características multiplataforma para un reinicio elegante e a instancia por defecto.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: envían mensaxes de notificación a systemd.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: analizan os descritores de escucha herdados.
- `install()`, `poll()`, `take()`, `clear()`: rexistran e consumen `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard`: controlan a admisión de novas tarefas e a espera do vaciado.
- `reexec(bin_path, arg_li)`: tras comprobar que o ficheiro de destino existe, executa no sitio o novo binario.

## Exemplo de uso

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Obter a implementación de reinicio elegante da plataforma actual (activa systemd en Linux e recorre a unha advertencia noutras plataformas)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Executar unha recarga elegante ou un vaciado de apagado segundo o sinal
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
