# sd_reload

ຫ້ອງສະໝຸດທີ່ຂຽນດ້ວຍ Rust ລ້ວນ ສຳລັບການແຈ້ງເຕືອນ systemd, ການເປີດໃຊ້ຜ່ານໂຊເຄັດ, ການຈັບສັນຍານ, ການປິດແບບງຽບສະຫງົບ ແລະ ການແທນທີ່ແບບຮ້ອນໃນທີ່.

ບໍ່ຕ້ອງອາໄສ `libsystemd` C ເລີຍ, ສອດຄ່ອງກັບໂໝດການດູແລ `Type=notify` ແລະ `ExecReload=kill -HUP $MAINPID`, ເຮັດໃຫ້ບໍລິການຫຼັງຈາກແທນທີ່ໄບນາຣີໃນ `/opt/bin` ແບບອະຕອມມິກແລ້ວ ສາມາດປິດຄຳຮ້ອງທີ່ຍັງດຳເນີນຢູ່ຢ່າງປອດໄພ ແລະ ສະຫຼັບໄປໃຊ້ອິມເຈດໃໝ່ໃນທີ່ ໂດຍບໍ່ເສຍ `$MAINPID`.

## ຄຸນສົມບັດ

- ຄຸນສົມບັດແບບຫຼອກລວງຂ້າມແພລດຟອມ: `GracefulReload` ລວບລວມການຈັບສັນຍານ, ການແຈ້ງເຕືອນສະຖານະ, ເດສຄຣິບເຕີຟັງ ແລະ ການແທນທີ່ແບບຮ້ອນໃນທີ່ ໄວ້ຢ່າງເປັນເອກະພາບ; Linux ໃຊ້ `LinuxReload`, ສ່ວນແພລດຟອມອື່ນໆໃຊ້ `WarnReload` ເປັນຄ່າເລີ່ມຕົ້ນເພື່ອສະແດງການເຕືອນແລ້ວຂ້າມໄປ, ຕໍ່ໄປສາມາດເຊື່ອມຕໍ່ການຈັດການໃໝ່ໄດ້ຕາມຄວາມຕ້ອງການ.
- `sd_notify` ຂອງ Rust ລ້ວນ: ຮອງຮັບທັງເສັ້ນທາງປົກກະຕິ ແລະ ໂຊເຄັດແບບຫຼອກລວງຂອງ Linux (ມີໜ້າໜ່ວຍ `@` ນຳໜ້າ), ເມື່ອບໍ່ໄດ້ຕັ້ງຄ່າ `NOTIFY_SOCKET` ຈະສົ່ງຄືນ `Ok(false)` ແບບງຽບໆ.
- ການແຈ້ງເຕືອນສະຖານະຢ່າງຄົບຖ້ວນ: ມີ `notify_ready`, `notify_reloading` (ລວມທັງ `MONOTONIC_USEC`), `notify_stopping`, `notify_status` ແລະ `notify_watchdog`.
- ການວິເຄາະການເປີດໃຊ້ຜ່ານໂຊເຄັດ: ກວດສອບ `LISTEN_PID` ແລະ ວິເຄາະ `LISTEN_FDS` ກັບ `LISTEN_FDNAMES`.
- ການຈັບສັນຍານແບບອະສິນຄະນະທີ່ປອດໄພ: ຈັບ `SIGHUP` (ໂຫຼດໃໝ່) ແລະ `SIGTERM`/`SIGINT` (ຢຸດບໍລິການ), ການຢຸດບໍລິການມີລຳດັບຄວາມສຳຄັນສູງກວ່າການໂຫຼດໃໝ່.
- ກະແຈກວັງກັ້ນການປິດແບບງຽບສະຫງົບ: `DrainGate` ປະຕິເສດວຽກໃໝ່ຫຼັງຈາກເລີ່ມປິດ, ລໍຖ້າໃຫ້ `DrainGuard` ທັງໝົດປົດປ່ອຍ ຫຼື ສົ່ງຄືນເວລາໝົດ; ມີວິທີຈັດລຽງ `reload_with_drain` ແລະ `shutdown_with_drain`.
- ການແທນທີ່ແບບຮ້ອນໃນທີ່: `reexec` ໃນ Unix ຈະໂຫຼດໄບນາຣີໃໝ່ໃນທີ່ຜ່ານ `execve` ໂດຍຍັງຮັກສາ PID ຂອງໂປຣເຊສໄວ້, ຫາກລົ້ມເຫຼວຈະກັບຄືນໃຊ້ກະແຈກວັງກັ້ນໂດຍອັດຕະໂນມັດ ແລະ ລາຍງານວ່າພ້ອມໃຊ້ງານ.

## ອິນເຕີເຟສ

- `GracefulReload`, `LinuxReload` (Linux ເທົ່ານັ້ນ), `WarnReload`, `PlatformReload`, `platform()`: ຄຸນສົມບັດການເລີ່ມໃໝ່ແບບງຽບສະຫງົບຂ້າມແພລດຟອມ ແລະ ອິນສະແຕນຊ໌ເລີ່ມຕົ້ນ.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: ສົ່ງຂໍ້ຄວາມແຈ້ງເຕືອນ systemd.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: ວິເຄາະເດສຄຣິບເຕີຟັງທີ່ສືບທອດມາ.
- `install()`, `poll()`, `take()`, `clear()`: ລົງທະບຽນ ແລະ ຮັບໃຊ້ `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard`: ຄວບຄຸມການຍອມຮັບວຽກໃໝ່ ແລະ ການລໍຖ້າປິດແບບງຽບສະຫງົບ.
- `reexec(bin_path, arg_li)`: ກວດສອບວ່າໄຟລ໌ເປົ້າໝາຍມີຢູ່ ແລ້ວຈຶ່ງດຳເນີນໄບນາຣີໃໝ່ໃນທີ່.

## ຕົວຢ່າງການນຳໃຊ້

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // ຮັບການຈັດການການເລີ່ມໃໝ່ແບບງຽບສະຫງົບຂອງແພລດຟອມປັດຈຸບັນ (Linux ເປີດໃຊ້ systemd, ສ່ວນແພລດຟອມອື່ນໆຈະສະແດງການເຕືອນແລ້ວກັບຄືນໃຊ້ຄ່າເດີມ)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // ດຳເນີນການໂຫຼດໃໝ່ແບບງຽບສະຫງົບ ຫຼື ປິດບໍລິການແບບງຽບສະຫງົບ ຕາມສັນຍານ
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
