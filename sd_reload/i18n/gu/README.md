# sd_reload

સંપૂર્ણ Rust માં અમલમાં મૂકાયેલ systemd નોટિફિકેશન, સોકેટ એક્ટિવેશન, સિગ્નલ કેપ્ચર, ગ્રેસફુલ ડ્રેઇનિંગ અને ઇન-પ્લેસ હોટ-રિપ્લેસમેન્ટ લાઇબ્રેરી.

શૂન્ય `libsystemd` C આધાર, `Type=notify` અને `ExecReload=kill -HUP $MAINPID` ઓપરેશન મોડ સાથે અનુકૂળ, જેથી સેવા `/opt/bin` માં બાઇનરીને એટોમિક રીતે બદલ્યા પછી `$MAINPID` ગુમાવ્યા વિના ચાલુ રહેલી વિનંતીઓને સુરક્ષિત રીતે ડ્રેઇન કરીને ઇન-પ્લેસ નવી ઇમેજ પર સ્વિચ કરી શકે.

## સુવિધાઓ

- ક્રોસ-પ્લેટફોર્મ એબ્સ્ટ્રેક્શન ટ્રેઇટ: `GracefulReload` સિગ્નલ, સ્ટેટસ નોટિફિકેશન, લિસનિંગ ડિસ્ક્રિપ્ટર અને ઇન-પ્લેસ હોટ-રિપ્લેસમેન્ટને એકસાથે સમાવે છે; Linux `LinuxReload` વાપરે છે, અન્ય પ્લેટફોર્મ ડિફૉલ્ટ રીતે `WarnReload` વાપરીને ચેતવણી છાપે છે અને છોડી દે છે, પછીથી જરૂર મુજબ નવું અમલીકરણ જોડી શકાય છે.
- સંપૂર્ણ Rust `sd_notify`: સામાન્ય પાથ અને Linux એબ્સ્ટ્રેક્ટ સોકેટ (`@` પ્રીફિક્સ) ને સપોર્ટ કરે છે, `NOTIFY_SOCKET` સેટ ન હોય ત્યારે શાંતિથી `Ok(false)` પરત કરે છે.
- સંપૂર્ણ સ્ટેટસ નોટિફિકેશન: `notify_ready`, `notify_reloading` (`MONOTONIC_USEC` સહિત), `notify_stopping`, `notify_status` અને `notify_watchdog` પૂરાં પાડે છે.
- સોકેટ એક્ટિવેશન પાર્સિંગ: `LISTEN_PID` ની ચકાસણી કરે છે અને `LISTEN_FDS` તથા `LISTEN_FDNAMES` ને પાર્સ કરે છે.
- એસિંક્રોનસ સિગ્નલ સુરક્ષિત કેપ્ચર: `SIGHUP` (રિલોડ) અને `SIGTERM`/`SIGINT` (સ્ટોપ) કેપ્ચર કરે છે, શટડાઉનની પ્રાથમિકતા રિલોડ કરતાં વધુ છે.
- ગ્રેસફુલ ડ્રેઇન ગેટ: `DrainGate` ડ્રેઇન પછીનાં નવાં કાર્યોને નકારે છે, તમામ `DrainGuard` મુક્ત થાય ત્યાં સુધી રાહ જુએ છે અથવા ટાઇમઆઉટ પરત કરે છે; `reload_with_drain` અને `shutdown_with_drain` ઓર્કેસ્ટ્રેશન પદ્ધતિઓ પૂરી પાડે છે.
- ઇન-પ્લેસ હોટ-રિપ્લેસમેન્ટ: Unix પર `reexec` એ `execve` દ્વારા નવી બાઇનરીને ઇન-પ્લેસ લોડ કરે છે અને પ્રોસેસ PID જાળવી રાખે છે, નિષ્ફળતા વખતે ગેટ આપોઆપ પુનઃસ્થાપિત કરે છે અને તૈયારીની જાણ કરે છે.

## ઇન્ટરફેસ

- `GracefulReload`, `LinuxReload` (કેવળ Linux), `WarnReload`, `PlatformReload`, `platform()`: ક્રોસ-પ્લેટફોર્મ ગ્રેસફુલ રિસ્ટાર્ટ ટ્રેઇટ અને ડિફૉલ્ટ ઇન્સ્ટન્સ.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: systemd નોટિફિકેશન સંદેશ મોકલે છે.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: વારસામાં મળેલા લિસનિંગ ડિસ્ક્રિપ્ટરને પાર્સ કરે છે.
- `install()`, `poll()`, `take()`, `clear()`: `Signal::Reload` / `Signal::Shutdown` ની નોંધણી અને વપરાશ કરે છે.
- `DrainGate`, `DrainGuard`: નવાં કાર્યોના પ્રવેશ અને ડ્રેઇન પ્રતીક્ષાનું નિયંત્રણ કરે છે.
- `reexec(bin_path, arg_li)`: લક્ષ્ય ફાઇલ અસ્તિત્વમાં છે તેની ચકાસણી પછી નવી બાઇનરીને ઇન-પ્લેસ ચલાવે છે.

## ઉપયોગ ડેમો

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // વર્તમાન પ્લેટફોર્મનું ગ્રેસફુલ રિસ્ટાર્ટ અમલીકરણ મેળવો (Linux માં systemd સક્રિય, બાકીના પ્લેટફોર્મ ચેતવણી સાથે ફૉલબૅક)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // સિગ્નલ મુજબ ગ્રેસફુલ રિલોડ અથવા સ્ટોપ ડ્રેઇન ચલાવો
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
