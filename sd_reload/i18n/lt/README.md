# sd_reload

Visiškai Rust kalba įgyvendinta „systemd" pranešimų, soketų aktyvavimo, signalų gaudymo, sklandaus užbaigimo ir vietoje atliekamo karštojo keitimo biblioteka.

Nėra jokių `libsystemd` C priklausomybių; pritaikyta `Type=notify` ir `ExecReload=kill -HUP $MAINPID` administravimo režimams, todėl atatominiu būdu pakeitus binarinį kataloge `/opt/bin`, paslauga gali neprarandant `$MAINPID` saugiai užbaigti vykdomus užklausimus ir vietoje pereiti prie naujos instancijos.

## Savybės

- Platformoms bendros abstrakcijos: `GracefulReload` vienodai apima signalus, būsenos pranešimus, klausymosi deskriptorius ir vietoje atliekamą karštąjį keitimą; Linux naudojama `LinuxReload`, o kitose platformose pagal nutylėjimą naudojama `WarnReload`, kuri išspaudžia įspėjimą ir praleidžia veiksmą, tačiau ateityje bus galima papildyti naujais įgyvendinimais.
- Visiškai Rust kalba įgyvendintas `sd_notify`: palaiko įprastas kelio nuorodas ir Linux abstrakčiuosius soketus (su `@` prefiksu); kai `NOTIFY_SOCKET` nenustatytas, tyliai grąžinama `Ok(false)`.
- Išsamūs būsenos pranešimai: teikiami `notify_ready`, `notify_reloading` (įskaitant `MONOTONIC_USEC`), `notify_stopping`, `notify_status` ir `notify_watchdog`.
- Soketų aktyvavimo analizė: tikrinamas `LISTEN_PID` ir analizuojami `LISTEN_FDS` bei `LISTEN_FDNAMES`.
- Asinchroninis ir saugus signalų gaudymas: gaunami `SIGHUP` (persikrovimas) bei `SIGTERM`/`SIGINT` (išjungimas); išjungimas turi didesnę prioritetinę reikšmę už persikrovimą.
- Sklandaus užbaigimo valdymas: `DrainGate` atmeta naujas užduotis po užbaigimo pradžios ir laukia, kol visi `DrainGuard` bus atlaisvinti, arba grąžina laiko limito viršijimą; teikiami `reload_with_drain` ir `shutdown_with_drain` koordinavimo metodai.
- Vietoje atliekamas karštasis keitimas: `reexec` Unix sistemoje per `execve` vietoje įkelia naują binarinį failą ir išsaugo proceso PID; nesėkmės atveju automatiškai atkuriamas valdymas ir pranešama apie paruoštumą.

## Sąsajos

- `GracefulReload`, `LinuxReload` (tik Linux), `WarnReload`, `PlatformReload`, `platform()`: platformoms bendri sklandaus persikrovimo mechanizmai ir numatytasis egzempliorius.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: „systemd" pranešimų siuntimas.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: paveldėtų klausymosi deskriptorių analizė.
- `install()`, `poll()`, `take()`, `clear()`: `Signal::Reload` / `Signal::Shutdown` registravimas ir apdorojimas.
- `DrainGate`, `DrainGuard`: naujų užduočių priėmimo ir užbaigimo laukimo valdymas.
- `reexec(bin_path, arg_li)`: patikrinus tikslinio failo buvimą, vietoje paleidžiamas naujas binarinis failas.

## Naudojimo pavyzdys

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Gauti sklandaus persikrovimo įgyvendinimą, tinkamą dabartinei platformai (Linux įjungia „systemd", o kitose platformose grįžtama į įspėjimo režimą)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Pagal signalą atlikti sklandų persikrovimą arba išjungimą ir užbaigti vykdomas užduotis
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
