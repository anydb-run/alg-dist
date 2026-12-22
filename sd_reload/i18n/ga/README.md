# sd_reload

Leabharlann iomlán in Rust a chomhlíonann fógraí systemd, gníomhachtú socrach, gabháil comharthaí, folúsú galánta agus athsholáthar te ar an áit.

Gan aon spleáchas C ar `libsystemd`; oiriúnaithe do phatrúin oibríochta `Type=notify` agus `ExecReload=kill -HUP $MAINPID`, rud a ligeann don tseirbhís, tar éis an binéireach in `/opt/bin` a athsholáthar go hatamach, na hiarratais atá ar siúl a fholúsú go sábháilte agus an t-íomhá nua a chur i bhfeidhm ar an láthair gan `$MAINPID` a chailleadh.

## Gnéithe

- Gné ilardáin: cuirtear comharthaí, fógraí stádais, tuairisceoirí éisteachta agus athsholáthar te ar an láthair faoi chuimsiú aonfhoirmeach `GracefulReload`; úsáideann Linux `LinuxReload`, agus ar ardáin eile úsáidtear `WarnReload` mar réamhshocrú chun rabhadh a thaispeáint agus an próiseas a scipeáil; is féidir cur i bhfeidhm nua a chur leis de réir mar is gá níos déanaí.
- `sd_notify` glan Rust: tacaíonn sé le gnáthchonairí agus le soicéid theoibíocha Linux (réimír `@`); mura bhfuil `NOTIFY_SOCKET` socraithe, filleann sé `Ok(false)` go ciúin.
- Fógraí stádais iomlána: soláthraítear `notify_ready`, `notify_reloading` (lena n-áirítear `MONOTONIC_USEC`), `notify_stopping`, `notify_status` agus `notify_watchdog`.
- Parsáil gníomhachtaithe soicéid: fíoraítear `LISTEN_PID` agus parsáiltear `LISTEN_FDS` agus `LISTEN_FDNAMES`.
- Gabháil shábháilte comharthaí asincrónacha: gabhtar `SIGHUP` (athlódáil) agus `SIGTERM`/`SIGINT` (múchadh); tá tosaíocht ag múchadh thar athlódáil.
- Geata folúsaithe ghalánta: diúltaíonn `DrainGate` d’fheidhmeanna nua tar éis an fholúsaithe, agus fanann sé go scaoilfear gach `DrainGuard` nó go bhfilleann sé le teorainn ama; soláthraítear modhanna eagrúcháin `reload_with_drain` agus `shutdown_with_drain`.
- Athsholáthar te ar an láthair: ar Unix, luchtaíonn `reexec` an binéireach nua ar an láthair trí `execve` agus coimeádann sé PID an phróisis; má theipeann sé, athchuirtear an geata go huathoibríoch agus tuairiscítear go bhfuil sé réidh.

## Comhéadain

- `GracefulReload`, `LinuxReload` (Linux amháin), `WarnReload`, `PlatformReload`, `platform()`: gné ilardáin le haghaidh atosaíochta galánta agus samplaí réamhshocraithe.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: seolann siad teachtaireachtaí fógra systemd.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: parsálann siad na tuairisceoirí éisteachta a fuarthas le hoidhreacht.
- `install()`, `poll()`, `take()`, `clear()`: cláraíonn agus ídíonn siad `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard`: rialaíonn siad cead isteach d’fheidhmeanna nua agus fanacht le folúsú.
- `reexec(bin_path, arg_li)`: tar éis a fhíorú go bhfuil an comhad sprice ann, forghníomhaíonn sé an binéireach nua ar an láthair.

## Léiriú úsáide

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Faigh cur i bhfeidhm atosaíochta galánta don ardán reatha (cumasaítear systemd ar Linux; ar na hardáin eile, rabhadh agus filleadh ar an rogha réamhshocraithe)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Déan athlódáil ghalánta nó folúsú múchta de réir an chomhartha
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
