# sd_reload

کتابخانه‌ای کاملاً Rust برای اعلان‌های systemd، فعال‌سازی سوکت، گرفتن سیگنال، تخلیهٔ منظم و جایگزینی گرمِ درجا.

بدون هیچ وابستگی‌ای به `libsystemd` C و سازگار با حالت‌های عملیاتی `Type=notify` و `ExecReload=kill -HUP $MAINPID`؛ به‌طوری که پس از جایگزینی اتمی باینری در `/opt/bin`، سرویس می‌تواند درخواست‌های درحال‌رسید را با حفظ `$MAINPID` به‌شکلی امن تخلیه کرده و تصویر جدید را درجا جایگزین کند.

## ویژگی‌ها

- ویژگی پلتفرم‌مستقل: `GracefulReload` سیگنال‌ها، اعلان‌های وضعیت، دسکتیپ‌های شنود و جایگزینی گرمِ درجا را به‌صورت یکپارچه پوشش می‌دهد؛ در Linux از `LinuxReload` و در سایر پلتفرم‌ها به‌طور پیش‌فرض از `WarnReload` برای نمایش هشدار و صرف‌نظر کردن استفاده می‌شود، اما در آینده می‌توان پیاده‌سازی‌های جدید را به‌دلخواه افزود.
- `sd_notify` کاملاً Rust: از مسیرهای معمول و سوکت‌های انتزاعی Linux (با پیشوند `@`) پشتیبانی می‌کند و اگر `NOTIFY_SOCKET` تنظیم نشده باشد، بی‌سروصدا `Ok(false)` را برمی‌گرداند.
- اعلان‌های وضعیت کامل: شامل `notify_ready`، `notify_reloading` (با `MONOTONIC_USEC`)، `notify_stopping`، `notify_status` و `notify_watchdog` است.
- تجزیهٔ فعال‌سازی سوکت: `LISTEN_PID` را بررسی کرده و `LISTEN_FDS` و `LISTEN_FDNAMES` را تجزیه می‌کند.
- گرفتن امن سیگنال‌ها به‌شکل غیرهمگام: سیگنال‌های `SIGHUP` (بازبارگذاری) و `SIGTERM`/`SIGINT` (خاموشی) را می‌گیرد؛ اولویت خاموشی از بازبارگذاری بیشتر است.
- کنترل‌گر تخلیهٔ منظم: `DrainGate` ورود وظایف جدید پس از آغاز تخلیه را رد کرده و تا آزاد شدن تمام `DrainGuard` یا انقضای مهلت منتظر می‌ماند؛ روش‌های هماهنگ‌کنندهٔ `reload_with_drain` و `shutdown_with_drain` نیز ارائه می‌دهد.
- جایگزینی گرمِ درجا: `reexec` در Unix با استفاده از `execve` باینری جدید را درجا بارگذاری می‌کند و PID فرایند را حفظ می‌کند؛ در صورت شکست، کنترل‌گر را به‌طور خودکار بازیابی کرده و وضعیت آماده‌بودن را گزارش می‌دهد.

## رابط‌ها

- `GracefulReload`، `LinuxReload` (فقط Linux)، `WarnReload`، `PlatformReload` و `platform()`: ویژگی راه‌اندازی مجدد منظمِ پلتفرم‌مستقل و نمونهٔ پیش‌فرض آن.
- `notify_raw(state)`، `notify_ready()`، `notify_reloading()`، `notify_stopping()`، `notify_status(text)` و `notify_watchdog()`: برای ارسال پیام‌های اعلان systemd استفاده می‌شوند.
- `listen_fd_li()` و `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: دسکتیپ‌های شنودِ به‌ارث‌رسیده را تجزیه می‌کنند.
- `install()`، `poll()`، `take()` و `clear()`: برای ثبت و مصرف `Signal::Reload` / `Signal::Shutdown` استفاده می‌شوند.
- `DrainGate` و `DrainGuard`: ورود وظایف جدید و انتظار برای پایان تخلیه را کنترل می‌کنند.
- `reexec(bin_path, arg_li)`: پس از بررسی وجود فایل هدف، باینری جدید را درجا اجرا می‌کند.

## نمونه استفاده

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // دریافت پیاده‌سازی راه‌اندازی مجدد منظمِ پلتفرم جاری (در Linux، systemd فعال می‌شود و
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // انجام بارگذاری مجدد نرم یا تخلیهٔ هنگام توقف بر اساس سیگنال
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
