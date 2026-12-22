# sd_reload

Biblioteka w czystym Rust implementująca powiadomienia systemd, aktywację gniazd, przechwytywanie sygnałów, eleganckie opróżnianie oraz gorącą wymianę w miejscu.

Zero zależności od C `libsystemd`, zgodność z trybami operacyjnymi `Type=notify` i `ExecReload=kill -HUP $MAINPID`; po atomowej wymianie pliku binarnego w `/opt/bin` usługa może bezpiecznie opróżnić bieżące żądania i przełączyć się w miejscu na nowy obraz bez utraty `$MAINPID`.

## Funkcje

- Abstrakcja wieloplatformowa: `GracefulReload` ujednolica obsługę sygnałów, powiadomień o stanie, deskryptorów nasłuchu i gorącej wymiany w miejscu; na Linuxie stosowany jest `LinuxReload`, na pozostałych platformach domyślnie `WarnReload` emituje ostrzeżenie i pomija operację, a kolejne implementacje można w miarę potrzeb włączać.
- Czysty Rustowy `sd_notify`: obsługa zwykłych ścieżek oraz abstrakcyjnych gniazd Linuxa (prefiks `@`); gdy `NOTIFY_SOCKET` nie jest ustawione, cicho zwraca `Ok(false)`.
- Pełne powiadomienia o stanie: `notify_ready`, `notify_reloading` (z `MONOTONIC_USEC`), `notify_stopping`, `notify_status` oraz `notify_watchdog`.
- Parsowanie aktywacji gniazd: weryfikacja `LISTEN_PID` oraz parsowanie `LISTEN_FDS` i `LISTEN_FDNAMES`.
- Asynchroniczne, bezpieczne przechwytywanie sygnałów: przechwytuje `SIGHUP` (ponowne ładowanie) oraz `SIGTERM`/`SIGINT` (wyłączenie); wyłączenie ma wyższy priorytet niż ponowne ładowanie.
- Bramka eleganckiego opróżniania: `DrainGate` odrzuca nowe zadania po rozpoczęciu opróżniania i czeka na zwolnienie wszystkich `DrainGuard` lub zwraca przekroczenie czasu; udostępnia metody koordynujące `reload_with_drain` i `shutdown_with_drain`.
- Gorąca wymiana w miejscu: `reexec` na Unix ładuje nowy plik binarny w miejscu przez `execve`, zachowując PID procesu; w razie niepowodzenia automatycznie przywraca bramkę i zgłasza gotowość.

## Interfejsy

- `GracefulReload`, `LinuxReload` (tylko Linux), `WarnReload`, `PlatformReload`, `platform()`: wieloplatformowe cechy eleganckiego ponownego uruchomienia oraz domyślne instancje.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: wysyłanie komunikatów powiadomień systemd.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: parsowanie odziedziczonych deskryptorów nasłuchu.
- `install()`, `poll()`, `take()`, `clear()`: rejestracja i obsługa `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard`: kontrola dopuszczania nowych zadań i oczekiwania na zakończenie opróżniania.
- `reexec(bin_path, arg_li)`: po sprawdzeniu istnienia docelowego pliku wykonuje w miejscu nowy plik binarny.

## Przykład użycia

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Pobierz implementację eleganckiego ponownego uruchomienia dla bieżącej platformy (na Linuxie włącz systemd, na pozostałych platformach przejdź do ostrzeżenia)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Wykonaj eleganckie ponowne ładowanie lub wyłączanie z opróżnianiem w odpowiedzi na sygnał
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
