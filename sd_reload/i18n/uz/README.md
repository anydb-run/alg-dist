# sd_reload

To'liq Rust asosida ishlab chiqilgan systemd bildirishnomalari, soket faollashtirish, signallarni qabul qilish, nozik bo'shatish va joyida issiq almashtirish kutubxonasi.

`libsystemd` C bog'liqligi mutlaqo yo'q; `Type=notify` va `ExecReload=kill -HUP $MAINPID` texnik xizmat rejimlariga moslashadi. Shu tufayli `/opt/bin` ichida ikkilik fayl atomar almashtirilgach, xizmat `$MAINPID` ni yo'qotmasdan o'tishdagi so'rovlarni xavfsiz bo'shatib, yangi obrazga joyida o'ta oladi.

## Xususiyatlar

- Platformalararo abstraksiya xususiyati: `GracefulReload` signallarni, holat bildirishnomalarini, tinglov deskriptorlarini va joyida issiq almashtirishni yagona tarzda qamrab oladi; Linux uchun `LinuxReload` dan, boshqa platformalar uchun esa standart ravishda ogohlantirish chiqarib jarayonni o'tkazib yuboradigan `WarnReload` dan foydalaniladi; keyinchalik zarur bo'lsa yangi implementatsiyalar qo'shilishi mumkin.
- Rust tili to'liq asosida ishlab chiqilgan `sd_notify`: oddiy yo'llar va Linux abstrakt soketlarini (`@` prefiksi) qo'llab-quvvatlaydi; `NOTIFY_SOCKET` sozlanmagan bo'lsa, xilvatgina `Ok(false)` qaytaradi.
- To'liq holat bildirishnomalari: `notify_ready`, `notify_reloading` (`MONOTONIC_USEC` bilan), `notify_stopping`, `notify_status` va `notify_watchdog` taqdim etiladi.
- Soket faollashtirishni tahlil qilish: `LISTEN_PID` ni tekshirish va `LISTEN_FDS` hamda `LISTEN_FDNAMES` ni tahlil qilish.
- Asinxron signal xavfsiz ushlab olish: `SIGHUP` (qayta yuklash) va `SIGTERM`/`SIGINT` (to'xtatish) signallarini ushlab olish; to'xtatish ustuvorligi qayta yuklashinga nisbatan yuqori.
- Yumshoq bo'shatish eshigi: `DrainGate` bo'shatishdan keyin yangi vazifalarni rad etadi, barcha `DrainGuard` lar bo'shatilishini yoki vaqt muddatining o'tishini kutadi; `reload_with_drain` va `shutdown_with_drain` boshqaruv usullarini taqdim etadi.
- Joyida issiq almashtirish: `reexec` Unix'da `execve` orqali yangi binary'ni joyida yuklaydi va jarayon PID'ini saqlab qoladi; muvaffaqiyatsizlikda eshikni avtomatik tiklaydi va tayyorlik haqida xabar beradi.

## Interfeys

- `GracefulReload`, `LinuxReload` (faqat Linux), `WarnReload`, `PlatformReload`, `platform()`: platformalararo yumshoq qayta ishga tushirish xususiyati va standart instansiyasi.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: systemd xabar yuborish.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: meros qilingan dinovchi deskriptorlarni tahlil qilish.
- `install()`, `poll()`, `take()`, `clear()`: `Signal::Reload` / `Signal::Shutdown` signalini ro'yxatga olish va qabul qilish.
- `DrainGate`, `DrainGuard`: yangi vazifalar kirishini va bo'shatishni kutishni nazorat qilish.
- `reexec(bin_path, arg_li)`: maqsad fayl mavjudligini tekshirgandan so'ng yangi binary'ni joyida ishga tushirish.

## Ishlatish namunasi

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Joriy platforma uchun yumshoq qayta ishga tushirish amaliyotini olish (Linux'da systemd yoqiladi, qolgan platformalarda ogohlantirish bilan ortga qaytariladi)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Signal asosida yumshoq qayta yuklash yoki to'xtatish bo'shatishini amalga oshirish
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
