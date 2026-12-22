# sd_reload

ไลบรารีที่ใช้งานได้ด้วย Rust ล้วนสำหรับการแจ้งเตือน systemd การเปิดใช้งานผ่านซ็อกเก็ต การดักจับสัญญาณ การระบายอย่างนุ่มนวล และการแทนที่แบบ hot-swap ในที่เดิม

ไม่มีการพึ่งพา C `libsystemd` เลย รองรับโหมดการดูแลระบบแบบ `Type=notify` และ `ExecReload=kill -HUP $MAINPID` ทำให้บริการหลังการแทนที่ไบนารีแบบอะตอมมิกใน `/opt/bin` สามารถระบายคำขอที่กำลังดำเนินการอย่างปลอดภัยและสลับไปยังอิมเมจใหม่ในที่เดิมได้ โดยไม่สูญเสีย `$MAINPID`

## คุณสมบัติ

- คุณลักษณะเชิงนามธรรมข้ามแพลตฟอร์ม: `GracefulReload` รวมการห่อสัญญาณ การแจ้งเตือนสถานะ ตัวบรรยายการฟัง และการแทนที่แบบ hot-swap ในที่เดิมไว้เป็นหนึ่งเดียว; Linux ใช้ `LinuxReload` ส่วนแพลตฟอร์มอื่นใช้ `WarnReload` เป็นค่าเริ่มต้นเพื่อแสดงคำเตือนและข้ามไป ซึ่งในภายหลังสามารถเชื่อมต่อการใช้งานใหม่ได้ตามต้องการ
- `sd_notify` แบบ Rust ล้วน: รองรับทั้งพาธปกติและซ็อกเก็ตนามธรรมของ Linux (คำนำหน้า `@`) เมื่อไม่ได้ตั้งค่า `NOTIFY_SOCKET` จะคืนค่า `Ok(false)` อย่างเงียบๆ
- การแจ้งเตือนสถานะครบถ้วน: มี `notify_ready`, `notify_reloading` (รวมถึง `MONOTONIC_USEC`), `notify_stopping`, `notify_status` และ `notify_watchdog`
- การแยกวิเคราะห์การเปิดใช้งานผ่านซ็อกเก็ต: ตรวจสอบ `LISTEN_PID` และแยกวิเคราะห์ `LISTEN_FDS` กับ `LISTEN_FDNAMES`
- การดักจับสัญญาณแบบอะซิงโครนัสที่ปลอดภัย: ดักจับ `SIGHUP` (โหลดใหม่) และ `SIGTERM`/`SIGINT` (ปิดระบบ) โดยการปิดระบบมีลำดับความสำคัญสูงกว่าการโหลดใหม่
- เกตการระบายอย่างนุ่มนวล: `DrainGate` ปฏิเสธงานใหม่หลังการระบาย รอจนกว่า `DrainGuard` ทั้งหมดจะถูกปล่อยหรือคืนค่าหมดเวลา; มีเมธอดจัดลำดับการทำงาน `reload_with_drain` และ `shutdown_with_drain`
- การแทนที่แบบ hot-swap ในที่เดิม: `reexec` บน Unix จะโหลดไบนารีใหม่ในที่เดิมผ่าน `execve` และคง PID ของโปรเซสไว้ เมื่อล้มเหลวจะกู้คืนเกตโดยอัตโนมัติและรายงานว่าพร้อม

## อินเทอร์เฟซ

- `GracefulReload`, `LinuxReload` (เฉพาะ Linux), `WarnReload`, `PlatformReload`, `platform()`: คุณลักษณะการรีสตาร์ทอย่างนุ่มนวลข้ามแพลตฟอร์มและอินสแตนซ์เริ่มต้น
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: ส่งข้อความแจ้งเตือน systemd
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: แยกวิเคราะห์ตัวบรรยายการฟังที่สืบทอดมา
- `install()`, `poll()`, `take()`, `clear()`: ลงทะเบียนและรับมาใช้ `Signal::Reload` / `Signal::Shutdown`
- `DrainGate`, `DrainGuard`: ควบคุมการรับงานใหม่และการรอระบาย
- `reexec(bin_path, arg_li)`: ตรวจสอบว่าไฟล์เป้าหมายมีอยู่แล้วจึงรันไบนารีใหม่ในที่เดิม

## ตัวอย่างการใช้งาน

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // รับการใช้งานการรีสตาร์ทอย่างนุ่มนวลสำหรับแพลตฟอร์มปัจจุบัน (Linux เปิดใช้งาน systemd แพลตฟอร์มอื่นแสดงคำเตือนและใช้ค่าถอยกลับ)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // ดำเนินการโหลดใหม่อย่างนุ่มนวลหรือปิดระบบพร้อมระบายตามสัญญาณ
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
