# sd_reload

Hreint Rust-safn sem útfærir systemd-tilkynningar, sokkatalsvirkjun, merkjatöku, faglega tæmingu og heita skiptingu á staðnum.

Engin C-undirstaða fyrir `libsystemd`; samræmist `Type=notify` og `ExecReload=kill -HUP $MAINPID` rekstrarham, svo þjónustan geti, eftir atómlausa skipti á tvístigsfærslu í `/opt/bin`, örugglega tæmt væntanlegar fyrirspurnir án þess að tapa `$MAINPID` og skipt um nýja mynd á staðnum.

## Eiginleikar

- Fjölplattformsabstraktíon: `GracefulReload` sameinar merki, stöðutilkynningar, hlustunarlýsingar og heita skiptingu á staðnum; á Linux er `LinuxReload` notað, en á öðrum plattformum er `WarnReload` notað sjálfgefið til að senda viðvörun og sleppa, og nýjar útfærslur má tengja síðar eftir þörfum.
- Hreint Rust `sd_notify`: styður venjulegar slóðir og Linux-abstract sokka (`@` forskeyti); ef `NOTIFY_SOCKET` er ekki stillt er `Ok(false)` skilað hljóðlega.
- Fullar stöðutilkynningar: býður upp á `notify_ready`, `notify_reloading` (með `MONOTONIC_USEC`), `notify_stopping`, `notify_status` og `notify_watchdog`.
- Greining sokkatalsvirkjunar: sannar `LISTEN_PID` og greinir `LISTEN_FDS` og `LISTEN_FDNAMES`.
- Ósamhliða og örugg merkjatöku: tekur `SIGHUP` (endurhlaðningu) og `SIGTERM`/`SIGINT` (stengingu); stenging hefur forgang fram yfir endurhlaðningu.
- Fagleg tæmingarstýring: `DrainGate` hafnar nýjum verkefnum eftir að tæming hefst og bíður þar til allir `DrainGuard` eru leystir eða tímamörk renna út; býður upp á `reload_with_drain` og `shutdown_with_drain` til að samræma ferlið.
- Heit skipting á staðnum: `reexec` notar `execve` á Unix til að hlaða nýrri tvístigsfærslu á staðnum og varðveita ferlis-PID; við mistök er stýringin endurstillt sjálfkrafa og tilbúinleiki tilkynntur.

## Viðmót

- `GracefulReload`, `LinuxReload` (aðeins Linux), `WarnReload`, `PlatformReload`, `platform()`: fjölplattformsfagleg endurræsingareinkenni og sjálfgefið tilvik.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: senda systemd-tilkynningaboð.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: greina erfðar hlustunarlýsingar.
- `install()`, `poll()`, `take()`, `clear()`: skráning og notkun `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard`: stjórna aðgengi nýrra verkefna og bið eftir tæmingu.
- `reexec(bin_path, arg_li)`: sannar að markskráin sé til og keyrir síðan nýja tvístigsfærslu á staðnum.

## Notkunardæmi

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Fá faglega endurræsingarútfærslu núverandi plattformar (Linux virkjar systemd, aðrar plattformar falla aftur til viðvörunar)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Framkvæma faglega endurhlaðningu eða stengingu og tæmingu eftir merkjum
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
