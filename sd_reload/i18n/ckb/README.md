# sd_reload

کتێبخانەیەکی بە تەواوی Rust کە ئاگادارکردنەوەکانی systemd، چالاککردنی سۆکێت، گرتنی سیگناڵ، بەتاڵکردنی ئارام و جێگۆڕکێی گەرمی لە جێ جێبەجێ دەکات.

هیچ وابەستەییەکی C بە `libsystemd` نییە؛ لەگەڵ شێوازی بەڕێوەبردنی `Type=notify` و `ExecReload=kill -HUP $MAINPID` سازگارە، بە جۆرێک کە دوای جێگۆڕکێی ئەتۆمی باینری لە `/opt/bin`، خزمەتگوزارییەکە بتوانێت داواکارییە لەڕێداکان بە ئاسایش بەتاڵ بکات و لە جێدا بگوازێتەوە بۆ وێنەی نوێ، بێ ئەوەی `$MAINPID` لەدەست بدات.

## تایبەتمەندییەکان

- تایبەتمەندییەکی پلاتفۆرم‌پارێز: `GracefulReload` سیگناڵ، ئاگادارکردنەوەی دۆخ، دێسکریپتەرەکانی گوێگرتن و جێگۆڕکێی گەرمی لە جێ بە شێوەیەکی یەکگرتوو دەپێچێتەوە؛ لە Linuxدا `LinuxReload` بەکار دێت، لە پلاتفۆرمەکانی دیکەدا بە شێوەی بنەڕەتی `WarnReload` ئاگادارکردنەوە دەردەدات و پێش دەچێت، و دواتر دەتوانرێت بەپێی پێویستی جێبەجێکردنی نوێ پێوە ببەسترێتەوە.
- `sd_notify`ی بە تەواوی Rust: ڕێگە بە ڕێڕەوی ئاسایی و سۆکێتی ئەبستراکتی Linux (پێشگری `@`) دەدات؛ کاتێک `NOTIFY_SOCKET` دیاری نەکراوە، بە بێ دەنگ `Ok(false)` دەگەڕێنێتەوە.
- ئاگادارکردنەوەی تەواوی دۆخ: `notify_ready`، `notify_reloading` (لەگەڵ `MONOTONIC_USEC`)، `notify_stopping`، `notify_status` و `notify_watchdog` دابین دەکات.
- شیکردنەوەی چالاککردنی سۆکێت: `LISTEN_PID` پشتڕاست دەکاتەوە و `LISTEN_FDS` و `LISTEN_FDNAMES` شیکارت دەکاتەوە.
- گرتنی ئاسایسی سیگناڵی ناهەمازمان: `SIGHUP` (دووبارە بارکردنەوە) و `SIGTERM`/`SIGINT` (داخستن) دەگرێتەوە؛ پێشینەی داخستن لە دووبارە بارکردنەوە بەرزترە.
- کۆنترۆڵی بەتاڵکردنی ئارام: `DrainGate` ئەرکی نوێی دوای دەستپێکردنی بەتاڵکردن ڕەت دەکاتەوە و چاوەڕوانی ئازادکردنی هەموو `DrainGuard`ەکان دەکات یان کاتی چاوەڕوانی تێدەپەڕێت؛ ڕێبازەکانی ڕێکخستنی `reload_with_drain` و `shutdown_with_drain` دابین دەکات.
- جێگۆڕکێی گەرمی لە جێ: `reexec` لە Unixدا بە `execve` باینری نوێ لە جێ بار دەکات و PIDی پرۆسەکە دەپارێزێت؛ لە کاتی شکستدا بە شێوەی خۆکار کۆنترۆڵی بەتاڵکردن دەگەڕێنێتەوە و دۆخی ئامادەیی ڕاپۆرت دەکات.

## ڕووکارەکان

- `GracefulReload`، `LinuxReload` (تەنها Linux)، `WarnReload`، `PlatformReload`، `platform()`：تایبەتمەندییەکانی دووبارە دەستپێکردنەوەی نەرم و نموونەی بنەڕەتی بۆ چەند پلاتفۆرمێک.
- `notify_raw(state)`، `notify_ready()`، `notify_reloading()`، `notify_stopping()`، `notify_status(text)`، `notify_watchdog()`：ناردنی پەیامی ئاگادارکردنەوەی systemd.
- `listen_fd_li()`، `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`：شیکردنەوەی دێسکریپتەرەکانی گوێگرتنی میراتگیراو.
- `install()`، `poll()`، `take()`، `clear()`：تۆمارکردن و بەکارهێنانی `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`، `DrainGuard`：کۆنترۆڵکردنی ڕێگەپێدان بە ئەرکە نوێکان و چاوەڕوانی بۆ بەتاڵکردنەوە.
- `reexec(bin_path, arg_li)`：دوای پشتڕاستکردنەوەی بوونی فایلە ئامانجەکە، بە جێی خۆی فایلە جێبەجێکراوە نوێیەکە جێبەجێ دەکات.

## پیشاندانی بەکارهێنان

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // بەدەستهێنانی جێبەجێکردنی دووبارە دەستپێکردنەوەی نەرم بۆ پلاتفۆرمی ئێستا (لە Linuxدا systemd چالاک دەکرێت، لە پلاتفۆرمەکانی دیکەدا ئاگادارکردنەوە و گەڕانەوە بۆ ڕێگای جێگرەوە)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // بەپێی سیگناڵ، دووبارە بارکردنەوەی نەرم یان بەتاڵکردنەوەی وەستاندن جێبەجێ بکە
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
