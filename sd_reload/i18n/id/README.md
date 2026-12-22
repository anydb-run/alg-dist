# sd_reload

Pustaka Rust murni untuk notifikasi systemd, aktivasi soket, penangkapan sinyal, pengosongan yang elegan, dan penggantian panas di tempat.

Tanpa dependensi C `libsystemd`, mendukung mode operasi `Type=notify` dan `ExecReload=kill -HUP $MAINPID`, sehingga setelah biner di `/opt/bin` diganti secara atomik, layanan dapat dengan aman mengosongkan permintaan yang sedang berjalan dan beralih ke citra baru di tempat tanpa kehilangan `$MAINPID`.

## Fitur

- Abstraksi lintas platform: `GracefulReload` menyatukan sinyal, notifikasi status, deskriptor pendengar, dan penggantian panas di tempat; Linux menggunakan `LinuxReload`, sedangkan platform lain secara default menggunakan `WarnReload` untuk menampilkan peringatan dan melewatkannya, dengan kemungkinan integrasi implementasi baru di kemudian hari sesuai kebutuhan.
- `sd_notify` Rust murni: Mendukung jalur biasa dan soket abstrak Linux (awalan `@`), serta mengembalikan `Ok(false)` secara senyap jika `NOTIFY_SOCKET` tidak diatur.
- Notifikasi status lengkap: Menyediakan `notify_ready`, `notify_reloading` (termasuk `MONOTONIC_USEC`), `notify_stopping`, `notify_status`, dan `notify_watchdog`.
- Analisis aktivasi soket: Memverifikasi `LISTEN_PID` serta menganalisis `LISTEN_FDS` dan `LISTEN_FDNAMES`.
- Penangkapan sinyal aman secara asinkron: Menangkap `SIGHUP` (muat ulang) dan `SIGTERM`/`SIGINT` (penutupan), dengan prioritas penutupan lebih tinggi daripada muat ulang.
- Gerbang pengosongan yang elegan: `DrainGate` menolak tugas baru setelah pengosongan dimulai, menunggu semua `DrainGuard` dilepaskan atau mengembalikan waktu habis; menyediakan metode orkestrasi `reload_with_drain` dan `shutdown_with_drain`.
- Penggantian panas di tempat: `reexec` memuat biner baru di tempat menggunakan `execve` pada Unix sambil mempertahankan PID proses; jika gagal, gerbang secara otomatis dipulihkan dan status siap dilaporkan.

## Antarmuka

- `GracefulReload`, `LinuxReload` (hanya Linux), `WarnReload`, `PlatformReload`, `platform()`: Fitur restart elegan lintas platform dan instans default.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: Mengirim pesan notifikasi systemd.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: Menganalisis deskriptor pendengar yang diwariskan.
- `install()`, `poll()`, `take()`, `clear()`: Mendaftarkan dan mengonsumsi `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard`: Mengontrol akses tugas baru dan penantian pengosongan.
- `reexec(bin_path, arg_li)`: Mengeksekusi biner baru di tempat setelah memverifikasi keberadaan file target.

## Contoh penggunaan

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Dapatkan implementasi restart elegan untuk platform saat ini (Linux mengaktifkan systemd, platform lain beralih ke peringatan)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Lakukan muat ulang yang elegan atau pengosongan penutupan berdasarkan sinyal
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
