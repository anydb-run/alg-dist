# sd_reload

Tīrā Rust valodā realizēta bibliotēka systemd paziņojumiem, ligzdu aktivizācijai, signālu uztveršanai, gludai iztukšošanai un siltajai nomaiņai uz vietas.

Nav `libsystemd` C atkarību; atbilst `Type=notify` un `ExecReload=kill -HUP $MAINPID` administrēšanas režīmam, ļaujot pakalpojumam pēc bināra faila atomāras nomaiņas `/opt/bin` droši iztukšot gaidošos pieprasījumus un uz vietas pārslēgties uz jauno attēlu, nezaudējot `$MAINPID`.

## Iespējas

- Platformu neatkarīgas abstrakcijas funkcionalitāte: `GracefulReload` vienoti apvieno signālus, statusa paziņojumus, klausīšanās desriptorus un siltās nomaiņas uz vietas funkcionalitāti; Linux tiek izmantots `LinuxReload`, bet citās platformās pēc noklusējuma tiek izmantots `WarnReload`, kas izdrukā brīdinājumu un izlaiž darbību, turklāt turpmāk var pievienot jaunas realizācijas pēc vajadzības.
- Tīrā Rust valodā realizēts `sd_notify`: atbalsta gan parastus ceļus, gan Linux abstraktās ligzdas (ar prefiksu `@`); ja `NOTIFY_SOCKET` nav iestatīts, klusi tiek atgriezts `Ok(false)`.
- Pilnīgs statusa paziņojumu klāsts: pieejami `notify_ready`, `notify_reloading` (ar `MONOTONIC_USEC`), `notify_stopping`, `notify_status` un `notify_watchdog`.
- Ligzdu aktivizācijas analīze: pārbauda `LISTEN_PID` un analizē `LISTEN_FDS` un `LISTEN_FDNAMES`.
- Asinhrona un signālu droša uztveršana: uztver `SIGHUP` (pārlādēšana) un `SIGTERM`/`SIGINT` (izslēgšana); izslēgšanai ir augstāka prioritāte nekā pārlādēšanai.
- Gludas iztukšošanas vārsts: `DrainGate` noraida jaunus uzdevumus pēc iztukšošanas sākuma un gaida, līdz visi `DrainGuard` tiek atbrīvoti, vai arī atgriež kļūdu par laika limitu; nodrošina `reload_with_drain` un `shutdown_with_drain` koordinācijas metodes.
- Siltā nomaiņa uz vietas: `reexec` Unix sistēmās ar `execve` uz vietas ielādē jaunu bināro failu, saglabājot procesa PID; neveiksmes gadījumā automātiski atjauno vārstu un paziņo par gatavību.

## Interfeisi

- `GracefulReload`, `LinuxReload` (tikai Linux), `WarnReload`, `PlatformReload`, `platform()`: platformu neatkarīgas gludas restartēšanas funkcionalitāte un noklusējuma instancēšana.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: systemd paziņojumu sūtīšana.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: mantoto klausīšanās desriptoru analīze.
- `install()`, `poll()`, `take()`, `clear()`: `Signal::Reload` / `Signal::Shutdown` reģistrēšana un apstrāde.
- `DrainGate`, `DrainGuard`: jaunu uzdevumu piekļuves un iztukšošanas gaidīšanas kontrole.
- `reexec(bin_path, arg_li)`: pēc mērķa faila esamības pārbaudes uz vietas izpilda jauno bināro failu.

## Lietošanas piemērs

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Iegūst gludas restartēšanas realizāciju pašreizējai platformai (Linux iespējo systemd, bet pārējās platformās atgriežas ar brīdinājumu)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Pēc signāla izpilda gludu pārlādēšanu vai izslēgšanas iztukšošanu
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
