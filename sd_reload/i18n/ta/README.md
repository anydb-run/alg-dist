# sd_reload

முழுமையாக Rust-இல் உருவாக்கப்பட்ட systemd அறிவிப்பு, சாக்கெட் செயலூக்கம், சிக்னல் பிடித்தல், அழுத்தமற்ற முடிவுறுத்தல் மற்றும் இடத்திலேயே சூடான மாற்றத்திற்கான நூலகம்.

`libsystemd` C சார்பு இல்லாமல், `Type=notify` மற்றும் `ExecReload=kill -HUP $MAINPID` செயல்பாட்டு முறைகளுக்கு ஏற்ப வடிவமைக்கப்பட்டுள்ளது; இதனால் `/opt/bin` இல் இருப்புருண் அணு மட்டத்தில் மாற்றிய பின்னரும், `$MAINPID` இழக்கப்படாமல் நடைபெற்றுக்கொண்டிருக்கும் கோரிக்கைகளைப் பாதுகாப்பாக முடிவுறுத்தி, புதிய இமேஜை இடத்திலேயே மாற்ற முடியும்.

## அம்சங்கள்

- தளச்சாரா அமூர்த்த அம்சம்: `GracefulReload` சிக்னல்கள், நிலை அறிவிப்புகள், கேட்பு விவரக்குறிகள் மற்றும் இடத்திலேயே சூடான மாற்றம் ஆகியவற்றை ஒருங்கிணைத்து உள்ளடக்குகிறது; Linux-இல் `LinuxReload` பயன்படுத்தப்படுகிறது, மற்ற தளங்களில் இயல்பாக `WarnReload` எச்சரிக்கையை வெளியிட்டு தவிர்க்கிறது; பின்னர் தேவைக்கேற்ப புதிய செயல்பாடுகளை இணைக்கலாம்.
- முழுமையான Rust `sd_notify`: சாதாரண பாதைகளையும் Linux அமூர்த்த சாக்கெட்டுகளையும் (`@` முன்னொட்டு) ஆதரிக்கிறது; `NOTIFY_SOCKET` அமைக்கப்படாதபோது அமைதியாக `Ok(false)` திருப்பித் தருகிறது.
- முழுமையான நிலை அறிவிப்புகள்: `notify_ready`, `notify_reloading` (`MONOTONIC_USEC` உட்பட), `notify_stopping`, `notify_status` மற்றும் `notify_watchdog` ஆகியவற்றை வழங்குகிறது.
- சாக்கெட் செயலூக்கப் பகுப்பாய்வு: `LISTEN_PID`-ஐச் சரிபார்த்து, `LISTEN_FDS` மற்றும் `LISTEN_FDNAMES` ஆகியவற்றைப் பகுப்பாய்வு செய்கிறது.
- இணையற்ற சிக்னல் பாதுகாப்புப் பிடித்தல்: `SIGHUP` (மறுபதிவு) மற்றும் `SIGTERM`/`SIGINT` (அணைப்பு) ஆகியவற்றைப் பிடிக்கிறது; அணைப்புக்கு மறுபதிவைவிட அதிக முன்னுரிமை உள்ளது.
- அழுத்தமற்ற முடிவுறுத்தல் கட்டுப்பாடு: `DrainGate` முடிவுறுத்தலுக்குப் பிறகு புதிய பணிகளை நிராகரித்து, அனைத்து `DrainGuard`-களும் விடுவிக்கப்படும் வரை காத்திருக்கிறது அல்லது காலமீடு திருப்பித் தருகிறது; `reload_with_drain` மற்றும் `shutdown_with_drain` ஒருங்கிணைப்பு முறைகளை வழங்குகிறது.
- இடத்திலேயே சூடான மாற்றம்: `reexec` Unix-இல் `execve` மூலம் புதிய இருப்புருண்ணியை இடத்திலேயே பதிவேற்றி, செயலியின் PID-ஐப் பாதுகாக்கிறது; தோல்வியடைந்தால் கட்டுப்பாட்டைத் தானாக மீட்டமைத்து, தயார்நிலையை அறிவிக்கிறது.

## இடைமுகங்கள்

- `GracefulReload`, `LinuxReload` (Linux மட்டும்), `WarnReload`, `PlatformReload`, `platform()`: தளச்சாரா அழுத்தமற்ற மறுதொடக்க அம்சங்கள் மற்றும் இயல்புநிலை உதாரணங்கள்.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: systemd அறிவிப்புச் செய்திகளை அனுப்புகின்றன.
- `listen_fd_li()`、`parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`：பரம்பரையாகப் பெறப்பட்ட கேட்பு விவரக்குறிகளைப் பகுப்பாய்வு செய்கிறது.
- `install()`、`poll()`、`take()`、`clear()`：`Signal::Reload` / `Signal::Shutdown` சமிக்ஞைகளைப் பதிவு செய்து நுகர்கிறது.
- `DrainGate`、`DrainGuard`：புதிய பணிகளின் நுழைவைக் கட்டுப்படுத்தி, காலியாகும் வரை காத்திருக்கிறது.
- `reexec(bin_path, arg_li)`：இலக்கு கோப்பு இருப்பதைச் சரிபார்த்த பிறகு, அதே இடத்தில் புதிய இருமக் கோப்பைச் செயல்படுத்துகிறது.

## பயன்பாட்டு விளக்கம்

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // தற்போதைய தளத்திற்கான அமைதியான மறுதொடக்கச் செயல்பாட்டைப் பெறுகிறது (Linux-இல் systemd இயக்கப்படும்; மற்ற தளங்களில் எச்சரிக்கை விடுத்து மீள்கைத்தடுப்பு பயன்படுத்தப்படும்)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // சமிக்ஞைக்கு ஏற்ப அமைதியான மறுசுமைப்படுதலை அல்லது நிறுத்தி காலியாக்குதலைச் செயல்படுத்துகிறது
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
