# sd_reload

Rust тілінде толық жүзеге асырылған systemd хабарламаларын жіберу, сокеттік белсендіруді талдау, сигналдарды қабылдау, жүйелі түрде босату және орнында жылы ауыстыру кітапханасы.

`libsystemd` C кітапханасына ешқандай тәуелділік жоқ; `Type=notify` және `ExecReload=kill -HUP $MAINPID` операциялық режимдеріне бейімделген. Бұл сервиске `/opt/bin` ішінде бинарлық файлды атомарлы түрде ауыстырғаннан кейін `$MAINPID` мәнін жоғалтпай, ағымдағы сұрауларды қауіпсіз босатып, жаңа образға орнында ауысуға мүмкіндік береді.

## Ерекшеліктері

- Платформалараралық абстракциялық сипаттамалар: `GracefulReload` сигналдарды, күй хабарламаларын, тыңдау дескрипторларын және орнында жылы ауыстыруды бірыңғай қаптамаға біріктіреді; Linux-та `LinuxReload` қолданылады, ал басқа платформаларда `WarnReload` стандартты түрде қолданылып, ескерту шығарады және осы әрекетті өткізіп жібереді, болашақта қажетті жаңа іске асыруларды қосуға болады.
- Rust тіліндегі таза `sd_notify`: кәдімгі жолдарды және Linux абстрактілік сокеттерін (`@` префиксімен) қолдайды; `NOTIFY_SOCKET` бапталмаған кезде үнсіз түрде `Ok(false)` қайтарады.
- Күй туралы толық хабарламалар: `notify_ready`, `notify_reloading` (`MONOTONIC_USEC` қоса), `notify_stopping`, `notify_status` және `notify_watchdog` функцияларын ұсынады.
- Сокеттік белсендіруді талдау: `LISTEN_PID` мәнін тексереді әрі `LISTEN_FDS` пен `LISTEN_FDNAMES` мәндерін талдайды.
- Асинхронды сигналдарды қауіпсіз қабылдау: `SIGHUP` (қайта жүктеу) және `SIGTERM`/`SIGINT` (өшіру) сигналдарын қабылдайды; жүйені өшіру басымдығы қайта жүктеуден жоғары.
- Жүйелі босатуды басқару: `DrainGate` босату аяқталғаннан кейін жаңа тапсырмаларды қабылдаудан бас тартады және барлық `DrainGuard` босатылғанша немесе уақыт шегі аяқталғанша күтеді; `reload_with_drain` және `shutdown_with_drain` үйлестіру әдістерін ұсынады.
- Орындық ыстық алмастыру: `reexec` Unix жүйесінде `execve` арқылы жаңа бинарлықты орында жүктеп, процесстің PID-ін сақтайды, сәтсіз болған жағдайда автоматты түрде шектеуді қалпына келтіріп, дайын екенін хабарлайды.

## Интерфейс

- `GracefulReload`、`LinuxReload`（тек Linux үшін）、`WarnReload`、`PlatformReload`、`platform()`：платформааралық әдемі қайта іске қосу сипаттамалары мен стандартты нұсқалары.
- `notify_raw(state)`、`notify_ready()`、`notify_reloading()`、`notify_stopping()`、`notify_status(text)`、`notify_watchdog()`：systemd хабарламаларын жіберу.
- `listen_fd_li()`、`parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`：мұра етілген тыңдау дескрипторларын талдау.
- `install()`、`poll()`、`take()`、`clear()`：`Signal::Reload` / `Signal::Shutdown` сигналдарын тіркеу және қабылдау.
- `DrainGate`、`DrainGuard`：жаңа тапсырмалардың кіруін және дренаждау күтімін басқару.
- `reexec(bin_path, arg_li)`：мақсатты файлдың бар екенін тексергеннен кейін жаңа бинарлықты орында іске қосу.

## Қолдану мысалы

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Ағымдағы платформадағы әдемі қайта іске қосу іске асырылымын алу (Linux жүйесінде systemd қосылады, қалған платформадарда ескерту беріліп резервтік тәсілге ауысу)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Сигналға сәйкес әдемі қайта жүктеуді немесе жойылу кезіндегі дренаждауды орындау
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
