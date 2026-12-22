# sd_reload

ശുദ്ധമായ Rust-ൽ നിർമിച്ച systemd അറിയിപ്പ്, സോക്കറ്റ് ആക്ടിവേഷൻ, സിഗ്നൽ ക്യാപ്ചർ, എലിഗന്റ് ഡ്രെയിൻ, ഇൻ-പ്ലേസ് ഹോട്ട് റീപ്ലേസ്‌മെന്റ് ലൈബ്രറി.

`libsystemd` C-ആശ്രയണം ഇല്ലാത്ത, `Type=notify` താനും `ExecReload=kill -HUP $MAINPID` ഓപ്പറേഷൻ മോഡുകളുമായി പൊരുത്തപ്പെടുന്ന; `/opt/bin`-ൽ ബൈനറി ആറ്റോമിക്കായി മാറ്റിയ ശേഷം `$MAINPID` നഷ്ടപ്പെടാതെ പ്രവർത്തനത്തിലുള്ള അഭ്യർത്ഥനകൾ സുരക്ഷിതമായി ഡ്രെയിൻ ചെയ്ത് ഇൻ-പ്ലേസിൽ പുതിയ ഇമേജിലേക്ക് സ്വിച്ച് ചെയ്യാൻ സേവനത്തെ സാധ്യമാക്കുന്നു.

## സവിശേഷതകൾ

- ക്രോസ്-പ്ലാറ്റ്‌ഫോം അബ്‌സ്ട്രാക്ഷൻ: `GracefulReload` സിഗ്നലുകൾ, സ്റ്റേറ്റ് അറിയിപ്പുകൾ, ലിസൺ ഡിസ്ക്രിപ്റ്ററുകൾ, ഇൻ-പ്ലേസ് ഹോട്ട് റീപ്ലേസ്‌മെന്റ് എന്നിവ ഏകീകൃതമായി പൊതിയുന്നു; Linux-ൽ `LinuxReload` ഉപയോഗിക്കുകയും മറ്റു പ്ലാറ്റ്‌ഫോമുകളിൽ പ്രകോപനം പുറപ്പെടുവിച്ച് സ്കിപ്പ് ചെയ്യുന്ന `WarnReload` ഡിഫോൾട്ടായി ഉപയോഗിക്കുകയും ചെയ്യുന്നു; പിന്നീട് ആവശ്യാനുസരണം പുതിയ ഇംപ്ലിമെന്റേഷനുകൾ ചേർക്കാം.
- ശുദ്ധ Rust `sd_notify`: സാധാരണ പാതകളും Linux അബ്‌സ്ട്രാക്റ്റ് സോക്കറ്റുകളും (`@` പ്രീഫിക്സ്) പിന്തുണയ്ക്കുന്നു; `NOTIFY_SOCKET` സജ്ജീകരിച്ചിട്ടില്ലെങ്കിൽ നിശ്ശബ്ദമായി `Ok(false)` തിരികെ നൽകുന്നു.
- പൂർണ്ണ സ്റ്റേറ്റ് അറിയിപ്പുകൾ: `notify_ready`, `notify_reloading` (`MONOTONIC_USEC` ഉൾപ്പെടെ), `notify_stopping`, `notify_status`, `notify_watchdog` എന്നിവ ലഭ്യമാണ്.
- സോക്കറ്റ് ആക്ടീവേഷൻ വിശകലനം: `LISTEN_PID` പരിശോധിച്ച് `LISTEN_FDS` ഉം `LISTEN_FDNAMES` ഉം വിശകലനം ചെയ്യുന്നു.
- അസംഗത സിഗ്നൽ സുരക്ഷിത പിടിച്ചെടുക്കൽ: `SIGHUP` (പുനഃലോഡ്) ഉം `SIGTERM`/`SIGINT` (ഷട്ട്ഡൗൺ) ഉം പിടിച്ചെടുക്കുന്നു; ഷട്ട്ഡൗണിന് പുനഃലോഡിനേക്കാൾ മുൻഗണന.
- നൈപുണ്യപൂർവ്വ ഡ്രെയിൻ ഗേറ്റിംഗ്: `DrainGate` ഡ്രെയിനിന് ശേഷമുള്ള പുതിയ ടാസ്‌കുകൾ നിരസിക്കുന്നു; എല്ലാ `DrainGuard`-കളും വിടുവിക്കുന്നതുവരെ കാത്തിരിക്കുകയോ ടൈംഔട്ട് തിരികെ നൽകുകയോ ചെയ്യുന്നു; `reload_with_drain` ഉം `shutdown_with_drain` ഉം ഓർക്കസ്ട്രേഷൻ മെソഡുകൾ നൽകുന്നു.
- ഇൻ-പ്ലേസ് ഹോട്ട് റീപ്ലേസ്‌മെന്റ്: Unix-ൽ `reexec`, `execve` വഴി പുതിയ ബൈനറി ഇൻ-പ്ലേസിൽ ലോഡ് ചെയ്യുകയും പ്രോസസ്സ് PID സംരക്ഷിക്കുകയും ചെയ്യുന്നു; പരാജയപ്പെട്ടാൽ ഗേറ്റിംഗ് ഓട്ടോമാറ്റിക്കായി പുനഃസ്ഥാപിച്ച് റെഡി നില അറിയിക്കുന്നു.

## ഇന്റർഫേസ്

- `GracefulReload`, `LinuxReload` (Linux-ൽ മാത്രം), `WarnReload`, `PlatformReload`, `platform()`: ക്രോസ്-പ്ലാറ്റ്‌ഫോം നൈപുണ്യപൂർവ്വ റീസ്റ്റാർട്ട് ട്രെയ്‌റ്റുകൾ യാഥാസ്ഥതിക ഇൻസ്റ്റൻസുകൾ.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: systemd അറിയിപ്പ് സന്ദേശങ്ങൾ അയയ്ക്കുന്നു.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: ഇൻഹെറിറ്റ് ചെയ്ത ലിസ്നിംഗ് ഫയൽ ഡിസ്ക്രിപ്റ്ററുകൾ വിശകലനം ചെയ്യുന്നു.
- `install()`, `poll()`, `take()`, `clear()`: `Signal::Reload` / `Signal::Shutdown` രജിസ്‌റ്റർ ചെയ്ത് ഉപയോഗിക്കുന്നു.
- `DrainGate`, `DrainGuard`: പുതിയ ടാസ്‌ക് പ്രവേശനവും ഡ്രെയിൻ കാത്തിരിപ്പും നിയന്ത്രിക്കുന്നു.
- `reexec(bin_path, arg_li)`: ലക്ഷ്യ ഫയൽ നിലവിലുണ്ടെന്ന് പരിശ

## ഉപയോഗ പ്രദർശനം

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // നിലവിലെ പ്ലാറ്റ്ഫോമിന്റെ ഗ്രേസ്‌ഫുൾ റീസ്റ്റാർട്ട് നടപടിക്രമം നേടുക (Linux-ൽ systemd സജീവമാക്കുക; മറ്റ് പ്ലാറ്റ്ഫോമുകളിൽ മുന്നറിയിപ്പ് നൽകി ഫോൾബാക്ക് ചെയ്യുക)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // സിഗ്നൽ അനുസരിച്ച് ഗ്രേസ്‌ഫുൾ റീലോഡ് നടത്തുക അല്ലെങ്കിൽ ഷട്ട്ഡൗൺ ഡ്രെയിൻ ചെയ്യുക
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
