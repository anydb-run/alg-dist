# sd_reload

Biblioteca em Rust puro para notificação do systemd, ativação de soquetes, captura de sinais, drenagem graciosa e substituição in-place.

Zero dependências C de `libsystemd`, compatível com os padrões operacionais `Type=notify` e `ExecReload=kill -HUP $MAINPID`, permitindo que o serviço, após a substituição atômica do binário em `/opt/bin`, drene com segurança as solicitações em andamento e alterne in-place para a nova imagem sem perder o `$MAINPID`.

## Características

- Trait abstrato multiplataforma: `GracefulReload` encapsula de forma unificada sinais, notificações de estado, descritores de escuta e substituição in-place; no Linux usa-se `LinuxReload`, em outras plataformas o padrão é `WarnReload`, que emite um aviso e ignora; novas implementações podem ser plugadas conforme a necessidade.
- `sd_notify` em Rust puro: suporta caminhos comuns e soquetes abstratos do Linux (prefixo `@`); quando `NOTIFY_SOCKET` não está definido, retorna silenciosamente `Ok(false)`.
- Notificação de estado completa: fornece `notify_ready`, `notify_reloading` (incluindo `MONOTONIC_USEC`), `notify_stopping`, `notify_status` e `notify_watchdog`.
- Análise de ativação de soquetes: valida `LISTEN_PID` e interpreta `LISTEN_FDS` e `LISTEN_FDNAMES`.
- Captura assíncrona segura de sinais: captura `SIGHUP` (recarregar) e `SIGTERM`/`SIGINT` (parar), com prioridade de desligamento acima de recarga.
- Portão de drenagem graciosa: `DrainGate` rejeita novas tarefas após a drenagem, aguarda a liberação de todas as instâncias de `DrainGuard` ou retorna um timeout; fornece métodos de orquestração `reload_with_drain` e `shutdown_with_drain`.
- Substituição in-place: `reexec` carrega o novo binário in-place via `execve` no Unix, preservando o PID do processo; em caso de falha, restaura automaticamente o portão e notifica o estado de pronto.

## Interface

- `GracefulReload`, `LinuxReload` (somente Linux), `WarnReload`, `PlatformReload`, `platform()`: trait de reinicialização graciosa multiplataforma e instâncias padrão.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: envia mensagens de notificação do systemd.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: interpreta descritores de escuta herdados.
- `install()`, `poll()`, `take()`, `clear()`: registra e consome `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard`: controla a admissão de novas tarefas e a espera de drenagem.
- `reexec(bin_path, arg_li)`: executa o novo binário in-place após validar a existência do arquivo de destino.

## Demonstração de uso

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Obtém a implementação de reinicialização graciosa da plataforma atual (Linux usa systemd; demais plataformas emitem aviso e fazem fallback)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Executa recarga graciosa ou drenagem de parada conforme o sinal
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
