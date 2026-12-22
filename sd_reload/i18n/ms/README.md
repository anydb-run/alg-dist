# sd_reload

Pustaka Rust tulen bagi pemberitahuan systemd, pengaktifan soket, penangkapan isyarat, penutupan lancar dan penggantian panas di tempat.

Tiada kebergantungan C `libsystemd`, serasi dengan mod operasi `Type=notify` dan `ExecReload=kill -HUP $MAINPID`, membolehkan perkhidmatan menggantikan binari secara atomik di `/opt/bin` sambil menutup permintaan yang sedang berjalan dengan selamat dan beralih ke imej baharu di tempat tanpa kehilangan `$MAINPID`.

## Ciri-ciri

- Abstraksi ciri rentas platform: `GracefulReload` menyatukan isyarat, pemberitahuan status, deskriptor pendengaran dan penggantian panas di tempat; Linux menggunakan `LinuxReload`, manakala platform lain secara lalai menggunakan `WarnReload` untuk mengeluarkan amaran dan melangkau proses tersebut, dengan pelaksanaan baharu boleh disepadukan kemudian mengikut keperluan.
- `sd_notify` Rust tulen: menyokong laluan biasa dan soket abstrak Linux (awalan `@`), dan mengembalikan `Ok(false)` secara senyap jika `NOTIFY_SOCKET` tidak ditetapkan.
- Pemberitahuan status lengkap: menyediakan `notify_ready`, `notify_reloading` (termasuk `MONOTONIC_USEC`), `notify_stopping`, `notify_status` dan `notify_watchdog`.
- Analisis pengaktifan soket: mengesahkan `LISTEN_PID` serta menganalisis `LISTEN_FDS` dan `LISTEN_FDNAMES`.
- Penangkapan isyarat selamat secara asinkron: menangkap `SIGHUP` (muat semula) dan `SIGTERM`/`SIGINT` (penutupan), dengan keutamaan penutupan lebih tinggi daripada muat semula.
- Pintu kawalan penutupan lancar: `DrainGate` menolak tugasan baharu selepas penutupan dimulakan, menunggu semua `DrainGuard` dilepaskan atau mengembalikan masa tamat; menyediakan kaedah penyelarasan `reload_with_drain` dan `shutdown_with_drain`.
- Penggantian panas di tempat: `reexec` menggunakan `execve` pada Unix untuk memuatkan binari baharu di tempat sambil mengekalkan PID proses; jika gagal, ia secara automatik memulihkan pintu kawalan dan melaporkan status sedia.

## Antara Muka

- `GracefulReload`, `LinuxReload` (Linux sahaja), `WarnReload`, `PlatformReload`, `platform()`: ciri muat semula lancar rentas platform dan instans lalai.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: menghantar mesej pemberitahuan systemd.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: menganalisis deskriptor pendengaran yang diwarisi.
- `install()`, `poll()`, `take()`, `clear()`: mendaftar dan menggunakan `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard`: mengawal kemasukan tugasan baharu dan menunggu penutupan selesai.
- `reexec(bin_path, arg_li)`: mengesahkan kewujudan fail sasaran sebelum melaksanakan binari baharu di tempat.

## Contoh Penggunaan

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Dapatkan pelaksanaan muat semula lancar untuk platform semasa (Linux mengaktifkan systemd, platform lain beralih kepada amaran)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Lakukan muat semula lancar atau penutupan dengan menunggu permintaan selesai mengikut isyarat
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
