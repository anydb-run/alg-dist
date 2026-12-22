# sd_reload

Tamamilə Rust-da həyata keçirilmiş systemd bildirişləri, soket aktivləşdirməsi, siqnal tutma, zərif boşaltma və yerində isti əvəzetmə kitabxanası.

`libsystemd` C asılılığından tam azaddır, `Type=notify` və `ExecReload=kill -HUP $MAINPID` əməliyyat rejimlərinə uyğunlaşdırılıb; xidmət `/opt/bin` altındakı ikili faylı atomik şəkildə əvəz etdikdən sonra `$MAINPID`-i itirmədən gözlənilən sorğuları təhlükəsiz şəkildə boşalda və yeni görüntüyə yerində keçə bilir.

## Xüsusiyyətlər

- Platformalararası abstraksiya xüsusiyyəti: `GracefulReload` siqnalları, vəziyyət bildirişlərini, dinləmə təsvirçilərini və yerində isti əvəzetməni vahid şəkildə birləşdirir; Linux-da `LinuxReload`, digər platformalarda isə standart olaraq xəbərdarlıq çıxaran və prosesi atlayan `WarnReload` istifadə olunur, gələcəkdə tələb olunduqda yeni reallaşdırmalar əlavə edilə bilər.
- Tamamilə Rust-da `sd_notify`: adi yolları və Linux abstrakt soketlərini (`@` prefiksi ilə) dəstəkləyir; `NOTIFY_SOCKET` təyin edilmədikdə sakit şəkildə `Ok(false)` qaytarır.
- Tam vəziyyət bildirişləri: `notify_ready`, `notify_reloading` (`MONOTONIC_USEC` daxil), `notify_stopping`, `notify_status` və `notify_watchdog` funksiyalarını təqdim edir.
- Soket aktivləşdirməsinin təhlili: `LISTEN_PID`-i yoxlayır, `LISTEN_FDS` və `LISTEN_FDNAMES`-i təhlil edir.
- Asinkron və siqnal-təhlükəsiz tutma: `SIGHUP` (yenidən yükləmə) və `SIGTERM`/`SIGINT` (dayandırma) siqnallarını tutur; sistemdən çıxış yenidən yükləmədən daha yüksək prioritetə malikdir.
- Zərif boşaltma qapısı: `DrainGate` boşaltma başlandıqdan sonra yeni tapşırıqları rədd edir, bütün `DrainGuard` instansları buraxılana qədər gözləyir və ya zaman aşımına qayıdır; `reload_with_drain` və `shutdown_with_drain` koordinasiya metodlarını təqdim edir.
- Yerində isti əvəzetmə: `reexec` Unix sistemlərində `execve` vasitəsilə yeni ikili faylı yerində yükləyir və proses PID-sini qoruyur; uğursuzluq halında qapını avtomatik bərpa edir və hazır vəziyyəti bildirir.

## İnterfeyslər

- `GracefulReload`, `LinuxReload` (yalnız Linux), `WarnReload`, `PlatformReload`, `platform()`: platformalararası zərif yenidən başladma xüsusiyyətləri və standart instanslar.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: systemd bildiriş mesajlarını göndərir.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: miras alınan dinləmə təsvirçilərini təhlil edir.
- `install()`, `poll()`, `take()`, `clear()`: `Signal::Reload` / `Signal::Shutdown` siqnallarını qeydiyyatdan keçirir və istehlak edir.
- `DrainGate`, `DrainGuard`: yeni tapşırıqların daxilolmasını və boşaltma gözləntisini idarə edir.
- `reexec(bin_path, arg_li)`: hədəf faylın mövcudluğunu yoxladıqdan sonra yeni ikili faylı yerində icra edir.

## İstifadə nümunəsi

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Cari platforma üçün zərif yenidən başladma reallaşdırmasını əldə edin (Linux-da systemd aktivləşir, digər platformalarda xəbərdarlıq ilə geri dönüş)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Siqnala uyğun olaraq zərif yenidən yükləmə və ya dayandırma zamanı boşaltma icra edin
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
