# sd_reload

ספרייה ב-Rust טהורה למסירת הודעות systemd, הפעלה באמצעות שקעים, לכידת אותות, פינוי מסודר והחלפה חמה במקום.

ללא תלות ב-C של `libsystemd`; תואם למצבי התפעול `Type=notify` ו-`ExecReload=kill -HUP $MAINPID`, המאפשרים להחליף באופן אטומי את הקובץ הבינארי ב-`/opt/bin` תוך פינוי בטוח של בקשות מתמשכות וללא אובדן של `$MAINPID`, ולאחר מכן לעבור למידה החדשה במקום.

## תכונות

- תכונה רב-פלטפורמית: `GracefulReload` מאגד באופן אחיד אותות, הודעות מצב, מתארי שמיעה והחלפה חמה במקום; ב-Linux נעשה שימוש ב-`LinuxReload`, ואילו בפלטפורמות אחרות נעשה שימוש ברירת מחדל ב-`WarnReload`, המפיק התראה ומדלג, כך שניתן יהיה להוסיף בהמשך יישומים חדשים לפי הצורך.
- `sd_notify` ב-Rust טהורה: תומך בנתיבים רגילים ובשקעים מופשטים של Linux (סימון `@`); כאשר `NOTIFY_SOCKET` אינו מוגדר, מחזיר בשקט `Ok(false)`.
- הודעות מצב מלאות: מספק `notify_ready`, `notify_reloading` (כולל `MONOTONIC_USEC`), `notify_stopping`, `notify_status` ו-`notify_watchdog`.
- ניתוח הפעלה באמצעות שקעים: מאמת את `LISTEN_PID` ומנתח את `LISTEN_FDS` ו-`LISTEN_FDNAMES`.
- לכידה אסינכרונית ובטוחה של אותות: לוכד את `SIGHUP` (טעינה מחדש) ואת `SIGTERM`/`SIGINT` (כיבוי); עדיפות הכיבוי גבוהה מזו של הטעינה מחדש.
- שער לפינוי מסודר: `DrainGate` מסרב למשימות חדשות לאחר תחילת הפינוי וממתין לשחרור כל ה-`DrainGuard` או מחזיר פג זמן; מספק שיטות תזמון `reload_with_drain` ו-`shutdown_with_drain`.
- החלפה חמה במקום: `reexec` טוען ב-Unix את הקובץ הבינארי החדש באמצעות `execve` תוך שמירה על מזהה התהליך; במקרה כישלון שוחזר השער אוטומטית ונמסר דיווח מוכנות.

## ממשקים

- `GracefulReload`, `LinuxReload` (Linux בלבד), `WarnReload`, `PlatformReload`, `platform()`: תכונת אתחול מחדש מסודר רב-פלטפורמית ומופע ברירת המחדל.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: שולח חבילת הודעות systemd.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: מנתח מתאי שמיעה שהועברו בירושה.
- `install()`, `poll()`, `take()`, `clear()`: רישום וצריכת `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard`: שליטה בקבלת משימות חדשות והמתנה לפינוי.
- `reexec(bin_path, arg_li)`: לאחר אימות קיום קובץ היעד, מבצע את הקובץ הבינארי החדש במקום.

## דוגמה לשימוש

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // קבל
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // ביצוע טעינה מחדש חלקה או פינוי במצב השבתה לפי אותות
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
