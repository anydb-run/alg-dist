# sd_reload

مكتبة مكتوبة بلغة Rust بالكامل لتنبيهات systemd وتفعيل المقابس وتقاط الإشارات والتفريغ السلس والاستبدال الساخن في الموقع.

بلا أي اعتماد على مكتبة `libsystemd` بلغة C، ومتوافقة مع أنماط التشغيل `Type=notify` و`ExecReload=kill -HUP $MAINPID`، ما يتيح للخدمة، بعد استبدال الملف الثنائي في `/opt/bin` ذريًا، تفريغ الطلبات قيد التنفيذ بأمان والتبديل إلى الصورة الجديدة في الموقع من دون فقدان `$MAINPID`.

## الميزات

- ميزات تجريدية متعددة المنصات: توحّد `GracefulReload` معالجة الإشارات وإشعارات الحالة واصفات الاستماع والاستبدال الساخن في الموقع؛ تستخدم Linux تنفيذ `LinuxReload`، بينما تستخدم المنصات الأخرى افتراضيًا `WarnReload` لإصدار تحذير وتجاوز العملية، مع إمكانية إضافة تطبيقات جديدة لاحقًا حسب الحاجة.
- `sd_notify` بلغة Rust بالكامل: تدعم المسارات العادية ومقابس Linux المجردة (البادئة `@`)، وتُرجع بهدوء `Ok(false)` إذا لم تكن `NOTIFY_SOCKET` مُعدة.
- إشعارات حالة كاملة: توفر `notify_ready` و`notify_reloading` (بما فيها `MONOTONIC_USEC`) و`notify_stopping` و`notify_status` و`notify_watchdog`.
- تحليل تفعيل المقابس: يتحقق من `LISTEN_PID` ويحلل `LISTEN_FDS` و`LISTEN_FDNAMES`.
- التقاط آمن للإشارات بشكل غير متزامن: يلتقط `SIGHUP` (إعادة التحميل) و`SIGTERM`/`SIGINT` (إيقاف التشغيل)، مع أولوية أعلى لإيقاف التشغيل على إعادة التحميل.
- بوابة التفريغ السلس: ترفض `DrainGate` المهام الجديدة بعد بدء التفريغ، وتنتظر حتى تُحرَّر جميع `DrainGuard` المهام أو تنتهي المهلة؛ وتوفر طريقتي التنسيق `reload_with_drain` و`shutdown_with_drain`.
- الاستبدال الساخن في الموقع: تستخدم `reexec` أمر `execve` على Unix لتحميل الملف الثنائي الجديد في الموقع مع الاحتفاظ بمعرف العملية (PID)، وعند الفشل تستعيد البوابة تلقائيًا وتُبلِّغ عن الجاهزية.

## الواجهات

- `GracefulReload` و`LinuxReload` (لـ Linux فقط) و`WarnReload` و`PlatformReload` و`platform()`: ميزات إعادة التشغيل السلس متعددة المنصات والنسخة الافتراضية.
- `notify_raw(state)` و`notify_ready()` و`notify_reloading()` و`notify_stopping()` و`notify_status(text)` و`notify_watchdog()`: ترسل رسائل تنبيه systemd.
- `listen_fd_li()` و`parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: تحلل واصفات الاستماع الموروثة.
- `install()` و`poll()` و`take()` و`clear()`: تسجّل وتستهلك `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate` و`DrainGuard`: تتحكمان في قبول المهام الجديدة وانتظار اكتمال التفريغ.
- `reexec(bin_path, arg_li)`: تتحقق من وجود الملف المستهدف ثم تنفّذ الملف الثنائي الجديد في الموقع.

## مثال على الاستخدام

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // الحصول على تنفيذ إعادة التشغيل السلس للمنصة الحالية (يُفعَّل systemd على Linux، ويُرجَع إلى إشعار تحذيري على المنصات الأخرى)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // تنفيذ إعادة التحميل السلس أو إيقاف التشغيل وتفريغ المهام وفقًا للإشارة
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
