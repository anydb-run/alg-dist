# sd_reload

Rust тилинде толук ишке ашырылган systemd билдирүүлөрүн, сокеттик активдештирүүнү, сигналдарды кармоону, жумшак бошотууну жана ордунан ысык алмаштырууну камсыздаган китепкана.

`libsystemd` C көз карандылыгы жок, `Type=notify` жана `ExecReload=kill -HUP $MAINPID` операциялык режимдерине ылайыктуу; кызмат `/opt/bin` ичинде бинардык файлды атомдук түрдө алмаштыргандан кийин, `$MAINPID` жоголбой туруп, азыркы суроолорду коопсуз бошотуп, жаңы образга ордунан которууга мүмкүндүк берет.

## Өзгөчөлүктөр

- Платформалар аралык абстракциялык өзгөчөлүк: `GracefulReload` сигналдарды, абал билдирүүлөрүн, угуп туруу дескрипторлорун жана ордунан ысык алмаштырууну бирдиктүү түрдө камтыйт; Linux үчүн `LinuxReload` колдонулат, башка платформаларда болсо `WarnReload` демейки түрдө эскертүү чыгарып, ары өтпөйт; кийинчерээк керек болсо жаңы ишке ашырууларды улаштырууга болот.
- Rust тилиндеги таза `sd_notify`: кадимки жолдорду жана Linux абстрактылуу сокеттерин (`@` префикстүү) колдойт; `NOTIFY_SOCKET` коюлбаганда, тынч түрдө `Ok(false)` кайтарат.
- Абалды толук билдирүү: `notify_ready`, `notify_reloading` (`MONOTONIC_USEC` менен), `notify_stopping`, `notify_status` жана `notify_watchdog` функцияларын сунуштайт.
- Сокеттик активдештирүүнү талдоо: `LISTEN_PID`ти текшерип, `LISTEN_FDS` жана `LISTEN_FDNAMES`ти талдайт.
- Асинхрондуу жана коопсуз сигналдарды кармоо: `SIGHUP` (кайра жүктөө) жана `SIGTERM`/`SIGINT` (өчүрүү) сигналдарын кармайт; өчүрүүнүн артыкчылыгы кайра жүктөөнүкүнөн жогору.
- Жумшак бошотууну башкаруу: `DrainGate` бошотуудан кийин жаңы тапшырмаларды кабыл албайт, бардык `DrainGuard` объекттери бошотулганга же убакыт чегинен чыкканга чейин күтөт; `reload_with_drain` жана `shutdown_with_drain` ыкмаларын сунуштайт.
- Ордунан ысык алмаштыруу: `reexec` Unix системасында `execve` аркылуу жаңы бинардык файлды ордунан жүктөп, процессдин PIDин сактайт; ишке ашпаса, автоматтык

## Интерфейс

- `GracefulReload`、`LinuxReload`（Linux үчүн гана）、`WarnReload`、`PlatformReload`、`platform()`：платформалар аралык жумшак кайра иштетүү өзгөчөлүктөрү жана демейки инстанстар.
- `notify_raw(state)`、`notify_ready()`、`notify_reloading()`、`notify_stopping()`、`notify_status(text)`、`notify_watchdog()`：systemd билдирүү пакеттерин жөнөтүү.
- `listen_fd_li()`、`parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`：мураска алынган тыңдоо дескрипторлорун талдоо.
- `install()`、`poll()`、`take()`、`clear()`：`Signal::Reload` / `Signal::Shutdown` сигналдарын каттоо жана колдонуу.
- `DrainGate`、`DrainGuard`：жаңы тапшырмалардын кирүүсүн жана бошотуп бүткөнчү күтүүнү башкаруу.
- `reexec(bin_path, arg_li)`：максаттуу файлдын бар экенин текшерип, ошол жерде жаңы бинардыкты иштетүү.

## Колдонуу мисалы

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Азыркы платформадагы жумшак кайра иштетүү ишке ашырылышын алуу (Linux үчүн systemd иштетилет, калган платформаларда эскертүү менен резервдик ыкмага өтүлөт)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Сигналга жараша жумшак кайра жүктөөнү же өчүрүүдө тапшырмаларды бошотууну аткаруу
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
