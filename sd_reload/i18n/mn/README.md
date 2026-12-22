# sd_reload

Цэвэр Rust-аар хэрэгжүүлсэн systemd мэдэгдэл, сокет идэвхжүүлэлт, дохио барих, эмх цэгцтэй ачаалал таслах болон байрлал дээрээ дулаан солих сан.

`libsystemd` C хамааралгүй, `Type=notify` болон `ExecReload=kill -HUP $MAINPID` үйлдлийн горимд тохирсон тул `/opt/bin` дэх гүйцэтгэх файлыг атомоор солихын дараа `$MAINPID`-ийг алдалгүйгээр хэрэгжиж буй хүсэлтүүдийг аюулгүй таслан, шинэ дүрсийг байрлал дээрээ сольж болно.

## Онцлог

- Платформ хоорондын абстракц: `GracefulReload` нь дохио, төлөвийн мэдэгдэл, сонсогч дескриптор болон байрлал дээрээ дулаан солих үйлдлийг нэгтгэн багтаадаг; Linux дээр `LinuxReload`-ийг ашиглах бөгөөд бусад платформт анхдагчлан `WarnReload`-ээр сэрэмжлүүлэлт гаргаж үйлдлийг алгасах ба цаашид шаардлагатай бол шинэ хэрэгжүүлэлт нэмж болно.
- Цэвэр Rust `sd_notify`: Эгэл зам болон Linux-ийн абстракт сокетийг (`@` урд тохируулга) дэмждэг; `NOTIFY_SOCKET` тохируулагдаагүй бол дуугүйхэн `Ok(false)` буцаана.
- Төлөвийн бүрэн мэдэгдэл: `notify_ready`, `notify_reloading` (`MONOTONIC_USEC`-ийг багтаасан), `notify_stopping`, `notify_status` болон `notify_watchdog`-ийг санал болгоно.
- Сокет идэвхжүүлэлтийн задлан: `LISTEN_PID`-ийг шалгаж, `LISTEN_FDS` болон `LISTEN_FDNAMES`-ийг задлана.
- Асинхрон дохиог аюулгүй барих: `SIGHUP` (дахин ачаалах) болон `SIGTERM`/`SIGINT` (унагах) дохиог барих ба унагах үйлдэл нь дахин ачаалахаас өндөр эрэмбэтэй.
- Эмх цэгцтэй ачаалал таслах хяналт: `DrainGate` нь ачаалал тасалсны дараах шинэ даалгаврыг татан буцааж, бүх `DrainGuard` сулрахыг хүлээх эсвэл хугацаа дуусахад буцах; `reload_with_drain` болон `shutdown_with_drain` зохицуулах аргыг санал болгоно.
- Байрлал дээрээ дулаан солих: `reexec` нь Unix дээр `execve` ашиглан шинэ гүйцэтгэх файлыг байрлал дээрээ ачаалж, процессын PID-ийг хадгална; бүтэлгүйтвэл хяналтыг автоматаар сэргээж, бэлэн болсныг мэдэгдэнэ.

## Интерфейс

- `GracefulReload`, `LinuxReload` (зөвхөн Linux), `WarnReload`, `PlatformReload`, `platform()`: Платформ хоорондын эмх цэгцтэй дахин ачааллын онцлог болон анхдагч инстанцууд.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: systemd мэдэгдлийн багцыг илгээнэ.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: Удамшсан сонсогч дескрипторуудыг задлана.
- `install()`, `poll()`, `take()`, `clear()`: `Signal::Reload` / `Signal::Shutdown`-ийг бүртгэж, хэрэглэнэ.
- `DrainGate`, `DrainGuard`: Шинэ даалгаврын оролтыг хянаж, ачаалал таслах хүлээлтийг зохицуулна.
- `reexec(bin_path, arg_li)`: Зорилтот файл оршин байгаа эсэхийг шалгасны дараа шинэ гүйцэтгэх файлыг байрлал дээрээ гүйцэтгэнэ.

## Хэрэглээний жишээ

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Одоогийн платформын эмх цэгцтэй дахин ачааллын хэрэгжүүлэлтийг авна (Linux дээр systemd-ийг идэвхжүүлж, бусад платформт сэрэмжлүүлэлт гаргаж буцна)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Дохионы дагуу эмх цэг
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
