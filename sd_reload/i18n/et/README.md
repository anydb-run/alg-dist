# sd_reload

Puhtalt Rustis rakendatud teek, mis toetab systemd-teateid, sokliaktiveerimist, signaalide püüdmist, sujuvat tühjendamist ja kohapealset soojas vahetamist.

Null `libsystemd` C-sõltuvust; sobivus `Type=notify` ja `ExecReload=kill -HUP $MAINPID` haldusrežiimidega, mis võimaldab teenusel `/opt/bin`-is binaarfaili atomaarselt asendada ja seejärel turvaliselt tühjendada pooleliolevad päringud ning kohapealselt vahetada uue kujutise, kaotamata `$MAINPID`-i.

## Omadused

- Platvormideülene abstraktsioon: `GracefulReload` ühendab signaalid, olekuteadised, kuulamidescriptorid ja kohapealse soojas vahetamise; Linuxis kasutatakse `LinuxReload`-i, teistel platvormidel kasutatakse vaikimisi `WarnReload`-i, mis väljastab hoiatuse ja jätab toimingud tegemata; hiljem saab vajaduse korral lisada uusi rakendusi.
- Puhtalt Rustis `sd_notify`: toetab tavalisi teid ja Linuxi abstraktseid sokleid (`@`-eesliitega); kui `NOTIFY_SOCKET` pole seatud, tagastab vaikimisi vaikselt `Ok(false)`.
- Täielik olekuteadistus: pakub `notify_ready`, `notify_reloading` (koos `MONOTONIC_USEC`-iga), `notify_stopping`, `notify_status` ja `notify_watchdog`.
- Sokliaktiveerimise analüüs: kontrollib `LISTEN_PID`-i ning analüüsib `LISTEN_FDS`-i ja `LISTEN_FDNAMES`-i.
- Asünkroonne ja signaaliturvaline püüdmine: püüab `SIGHUP`-i (taaslaadimine) ning `SIGTERM`/`SIGINT`-i (väljalülitamine); väljalülitamise prioriteet on kõrgem kui taaslaadimisel.
- Sujuva tühjendamise värav: `DrainGate` keeldub pärast tühjendamist uusi ülesandeid vastu võtmast, ootab kõigi `DrainGuard`-ide vabastamist või tagastab ajapiirangu; pakub koordineerimismeetodeid `reload_with_drain` ja `shutdown_with_drain`.
- Kohapealne soe vahetus: `reexec` laadib Unixis `execve` kaudu kohapealselt uue binaarfaili, säilitades protsessi PID; tõrke korral taastab automaatselt värava ja teatab valmisolekust.

## Liidesed

- `GracefulReload`, `LinuxReload` (ainult Linux), `WarnReload`, `PlatformReload`, `platform()`: platvormideülesed sujuva taaskäivitamise omadused ja vaikimisi instantsid.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: systemd-teatiste saatmine.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: päritud kuulamidescriptorite analüüs.
- `install()`, `poll()`, `take()`, `clear()`: `Signal::Reload` / `Signal::Shutdown` registreerimine ja tarbimine.
- `DrainGate`, `DrainGuard`: uute ülesannete vastuvõtmise ja tühjendamise ootamise juhtimine.
- `reexec(bin_path, arg_li)`: kontrollib sihtfaili olemasolu ja käivitab seejärel uue binaarfaili kohapeal.

## Kasutusnäide

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Hangi praeguse platvormi sujuva taaskäivituse teostus (Linuxis lubatakse systemd, teistel platvormidel hoiatatakse ja langetakse varulahendusele)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Signaali järgi teosta sujuv uuestilaadimine või seiskamise tühjendamine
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
