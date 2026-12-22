# sd_reload

خالص Rust میں بنی systemd نوٹیفیکیشن، سوکٹ ایکٹیویشن، سگنل کیپچر، ایگریفل ڈرین اور ان پلےس ہاٹ ریلپلیسمنٹ لائبریری۔

`libsystemd` C پر کوئی انحصار نہیں، `Type=notify` اور `ExecReload=kill -HUP $MAINPID` آپریشنل موڈز کے مطابق، جس سے سروس `/opt/bin` میں بائنری کے ایٹامک ریلپلیسمنٹ کے بعد `$MAINPID` کھوئے بغیر جاری درخواستوں کو محفوظ طور پر ڈرین کرکے اسی مقام پر نئی امیج پر سوئچ کر سکتی ہے۔

## خصوصیات

- کراس پلیٹ فارم ابسٹریکٹڈ ٹریٹس: `GracefulReload` سگنل، اسٹیٹ نوٹیفیکیشن، لسننگ ڈسکرپٹرز اور ان پلےس ہاٹ ریلپلیسمنٹ کو یکجا اینکیپسیولٹ کرتی ہے؛ Linux پر `LinuxReload` استعمال ہوتا ہے، دیگر پلیٹ فارمز پر ڈیفالٹ `WarnReload` انتباہ جاری کر کے چھوڑ دیتی ہے، مستقبل میں حسبِ ضرورت نئے اطلاق شامل کیے جا سکتے ہیں۔
- خالص Rust `sd_notify`: عام پاتھوں اور Linux ابسٹریکٹ سوکٹس (`@` پریفکس) دونوں کی حمایت؛ اگر `NOTIFY_SOCKET` سیٹ نہ ہو تو خاموشی سے `Ok(false)` لوٹاتا ہے۔
- مکمل اسٹیٹ نوٹیفیکیشن: `notify_ready`، `notify_reloading` (`MONOTONIC_USEC` سمیت)، `notify_stopping`، `notify_status` اور `notify_watchdog` فراہم کرتی ہے۔
- سوکٹ ایکٹیویشن پارسنگ: `LISTEN_PID` کی تصدیق کرتی ہے اور `LISTEN_FDS` اور `LISTEN_FDNAMES` کو پارس کرتی ہے۔
- ایسنگنوس سگنل سیف کیپچر: `SIGHUP` (ریلوڈ) اور `SIGTERM`/`SIGINT` (شٹ ڈاؤن) کیپچر کرتی ہے؛ شٹ ڈاؤن کی ترجیح ریلوڈ سے اوپر ہے۔
- ایگریفل ڈرین گیٹنگ: `DrainGate` ڈرین مکمل ہونے کے بعد نئے ٹاسکس مسترد کرتی ہے، تمام `DrainGuard` کے ریلیز ہونے یا ٹائم آؤٹ واپس آنے تک انتظار کرتی ہے؛ ترتیب کے لیے `reload_with_drain` اور `shutdown_with_drain` میتھڈز فراہم کرتی ہے۔
- ان پلےس ہاٹ ریلپلیسمنٹ: `reexec` Unix پر `execve` کے ذریعے اسی مقام پر نئی بائنری لوڈ کرتی ہے اور پروسیس PID برقرار رکھتی ہے؛ ناکامی پر خودکار طور پر گیٹ بحال کرتی ہے اور ریڈی رپورٹ کرتی ہے۔

## انٹرفیس

- `GracefulReload`، `LinuxReload` (صرف Linux)، `WarnReload`، `PlatformReload`، `platform()`: کراس پلیٹ فارم ایگریفل ریسٹارٹ ٹریٹس اور ڈیفالٹ انسٹنسز۔
- `notify_raw(state)`، `notify_ready()`، `notify_reloading()`، `notify_stopping()`، `notify_status(text)`، `notify_watchdog()`: systemd نوٹیفیکیشن پیغامات بھیجتے ہیں۔
- `listen_fd_li()`، `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: انہیٹ کیے گئے لسننگ ڈسکرپٹرز کو پارس کرتے ہیں۔
- `install()`، `poll()`، `take()`، `clear()`: `Signal::Reload` / `Signal::Shutdown` کو رجسٹر اور کنزیوم کرتے ہیں۔
- `DrainGate`، `DrainGuard`: نئے ٹاسکس کی داخلے کی اجازت اور ڈرین انتظار کو کنٹرول کرتے ہیں۔
- `reexec(bin_path, arg_li)`: ہدفی فائل کی موجودگی کی تصدیق کے بعد اسی مقام پر نئی بائنری ایگزیکیوٹ کرتی ہے۔

## استعمال کی نمائش

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // موجودہ پلیٹ فارم کے لیے ایگریفل ریسٹارٹ اطلاق حاصل کریں (Linux پر systemd فعال، باقی پلیٹ فارمز پر انتباہی فیل بیک)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // سگنل کے مطابق ایگریفل ریلوڈ یا شٹ ڈاؤن ڈرین انجام دیں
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
