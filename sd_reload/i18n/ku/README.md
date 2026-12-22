# sd_reload

Pirtûkxaneyeke bi Rusta saf ji bo ragihandina systemd, çalakkirina soketê, girtina nîşanan, valakirina nerm û guhertina germ a li cihê xwe.

Tu girêdayîbûna C ya `libsystemd` tune ye; bi awayên xebitandinê yên `Type=notify` û `ExecReload=kill -HUP $MAINPID` re lihevhatî ye, da ku piştî guhertina atomî ya binarî di `/opt/bin` de, xizmet bikaribe daxwazên di rê de bi awayekî ewle vala bike û bêyî windakirina `$MAINPID` bi nûvekirina li cihê xwe derbasî wêneya nû bibe.

## Taybetmendî

- Taybetmendiya abstrakta çend-platformî: `GracefulReload` nîşanan, ragihandina rewşê, despotên guhdarîkirinê û guhertina germ a li cihê xwe bi awayekî yekgirtî digire nav xwe; li Linuxê `LinuxReload` tê bikaranîn, li platformên din jî bi standardî `WarnReload` hişyariyan derdixe û vê pêvajoyê derbas dike; paşê dikare li gorî hewcedariyê bi pêkanînên nû ve were girêdan.
- `sd_notify` ya bi Rusta saf: rêyên asayî û soketên abstrakt ên Linuxê (bi pêşgirava `@`) piştgirî dike; dema `NOTIFY_SOCKET` nehatiye danîn, bêdeng `Ok(false)` vedigerîne.
- Ragihandina rewşê ya temam: `notify_ready`, `notify_reloading` (bi `MONOTONIC_USEC` re), `notify_stopping`, `notify_status` û `notify_watchdog` pêşkêş dike.
- Şîrovekirina çalakkirina soketê: `LISTEN_PID` piştrast dike û `LISTEN_FDS` û `LISTEN_FDNAMES` şîrove dike.
- Girtina nîşanan a asînkron û ewle: `SIGHUP` (nûbarvekirin) û `SIGTERM`/`SIGINT` (rawestandin) digire; pêşîtiya rawestandinê ji nûbarvekirinê bilindtir e.
- Kontrola valakirina nerm: `DrainGate` peywirên nû piştî destpêkirina valakirinê red dike û li benda berdana hemû `DrainGuard`-an dimîne an jî dema bendê derbas dibe; rêbazên rêkxistinê yên `reload_with_drain` û `shutdown_with_drain` pêşkêş dike.
- Guhertina germ a li cihê xwe: `reexec` li ser Unixê bi `execve` binarîya nû li cihê xwe bar dike û PID-a pêvajoyê diparêze; di dema têkçûnê de kontrola valakirinê bixweber vedigere û rewşa amadebûnê ragihîne.

## Navgîn

- `GracefulReload`, `LinuxReload` (tenê Linux), `WarnReload`, `PlatformReload`, `platform()`: taybetmendiyên nûbarvekirina nerm ên çend-platformî û nimûneya standard.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: peyamên ragihandina systemd dişînin.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: despotên guhdarîkirinê yên mîrasgirtî şîrove dikin.
- `install()`, `poll()`, `take()`, `clear()`: `Signal::Reload` / `Signal::Shutdown` qeyd dikin û dixwin.
- `DrainGate`, `DrainGuard`: destûra peywirên nû û bendana valakirinê kontrol dikin.
- `reexec(bin_path, arg_li)`: piştî piştrastkirina hebûna pelê armanc, binarîya nû li cihê xwe pêk tîne.

## Nîşandana bikaranînê

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Pêkanîna nûbarvekirina nerm a platforma heyî bistînin (li Linuxê systemd çalak dike, li platformên din bi hişyariyê vedigere)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Li gorî nîşanê nûbarvekirineke nerm an valakirina rawestandinê pêk bînin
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
