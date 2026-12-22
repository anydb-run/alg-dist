# sd_reload

ଶୁଦ୍ଧ Rustରେ କାର୍ଯ୍ୟାନ୍ୱିତ systemd ସୂଚନା, ସକେଟ୍ ସକ୍ରିୟକରଣ, ସିଗ୍ନାଲ୍ ଧାରଣ, ସୂକ୍ଷ୍ମ ଡ୍ରେନ୍ ଏବଂ ଇନ୍-ପ୍ଲେସ୍ ହଟ୍-ରିପ୍ଲେସ୍ମେଣ୍ଟ ଲାଇବ୍ରେରୀ।

`libsystemd` C ଉପରେ କୌଣସି ନିର୍ଭରତା ନାହିଁ; `Type=notify` ଏବଂ `ExecReload=kill -HUP $MAINPID` ପରିଚାଳନା ମୋଡ୍‌କୁ ସମର୍ଥନ କରେ, ଯାହାଦ୍ୱାରା `/opt/bin`ରେ ବାଇନାରୀକୁ ପରମାଣୁ ଭାବେ ବଦଳାଇବା ପରେ `$MAINPID` ହରାଇବା ବିନା ଚାଲିଥିବା ଅନୁରୋଧଗୁଡ଼ିକୁ ସୁରକ୍ଷିତ ଭାବେ ଡ୍ରେନ୍ କରି ଇନ୍-ପ୍ଲେସ୍ ନୂଆ ଇମେଜ୍‌କୁ ସ୍ୱିଚ୍ କରାଯାଇପାରେ।

## ବୈଶିଷ୍ଟ୍ୟ

- କ୍ରସ୍-ପ୍ଲାଟଫର୍ମ ଆବ୍ଷ୍ଟ୍ରାକ୍ସନ୍ ବୈଶିଷ୍ଟ୍ୟ: `GracefulReload` ସିଗ୍ନାଲ୍, ସ୍ଥିତି ସୂଚନା, ଲିସେନ୍ ଡିସ୍କ୍ରିପ୍ଟର୍ ଏବଂ ଇନ୍-ପ୍ଲେସ୍ ହଟ୍-ରିପ୍ଲେସ୍ମେଣ୍ଟକୁ ଏକୀକୃତ ଭାବେ ପ୍ୟାକେଜ୍ କରେ; Linuxରେ `LinuxReload` ବ୍ୟବହାର କରେ, ଅନ୍ୟ ପ୍ଲାଟଫର୍ମଗୁଡ଼ିକ ଡିଫଲ୍ଟରେ `WarnReload` ମାଧ୍ୟମରେ ସତର୍କତା ପ୍ରଦାନ କରି ଏହାକୁ ଛାଡ଼ିଦିଏ, ଏବଂ ପରେ ଆବଶ୍ୟକତା ଅନୁସାରେ ନୂଆ କାର୍ଯ୍ୟାନ୍ୱୟନ ସଂଯୋଜନ କରାଯାଇପାରେ।
- ଶୁଦ୍ଧ Rust `sd_notify`: ସାଧାରଣ ପଥ ଏବଂ Linux ଅବଷ୍ଟ୍ରାକ୍ଟ ସକେଟ୍ (`@` ପ୍ରିଫିକ୍ସ)କୁ ସମର୍ଥନ କରେ, `NOTIFY_SOCKET` ସେଟ୍ ନ ଥିଲେ ଚୁପଚାପ୍ `Ok(false)` ରିଟର୍ନ କରେ।
- ପୂର୍ଣ୍ଣ ସ୍ଥିତି ବିଜ୍ଞପ୍ତି: `notify_ready`, `notify_reloading` (`MONOTONIC_USEC` ସହିତ), `notify_stopping`, `notify_status` ଏବଂ `notify_watchdog` ପ୍ରଦାନ କରେ।
- ସକେଟ୍ ଆକ୍ଟିଭେସନ୍ ପାର୍ସିଂ: `LISTEN_PID` ଯାଞ୍ଚ କରେ ଏବଂ `LISTEN_FDS` ଓ `LISTEN_FDNAMES` ପାର୍ସ କରେ।
- ଅସିଙ୍କ୍ରୋନସ୍ ସିଗନାଲ୍-ସୁରକ୍ଷିତ ଧରିବା: `SIGHUP` (ପୁନଃଲୋଡ୍) ଏବଂ `SIGTERM`/`SIGINT` (ବନ୍ଦ) ଧରେ, ସଟଡାଉନ୍ ପ୍ରାଥମିକତା ପୁନଃଲୋଡ୍ ଠାରୁ ଅଧିକ।
- ଗ୍ରେସଫୁଲ୍ ଡ୍ରେନ୍ ଗେଟିଂ: `DrainGate` ଡ୍ରେନ୍ ପରେ ନୂତନ କାର୍ଯ୍ୟ ଅସ୍ୱୀକାର କରେ, ସମସ୍ତ `DrainGuard` ମୁକ୍ତ ହେବା ପର୍ଯ୍ୟନ୍ତ ଅପେକ୍ଷା କରେ କିମ୍ବା ଟାଇମଆଉଟ୍ ରିଟର୍ନ କରେ; `reload_with_drain` ଏବଂ `shutdown_with_drain` ସଂଯୋଜନା ପଦ୍ଧତି ପ୍ରଦାନ କରେ।
- ଇନ୍-ପ୍ଲେସ୍ ହଟ୍ ରିପ୍ଲେସମେଣ୍ଟ: `reexec` Unix ରେ `execve` ମାଧ୍ୟମରେ ନୂତନ ବାଇନାରୀକୁ ଇନ୍-ପ୍ଲେସ୍ ଲୋଡ୍ କରେ ଏବଂ ପ୍ରୋସେସ୍ PID ସଂରକ୍ଷଣ କରେ, ବିଫଳ ହେଲେ ସ୍ୱଚାଳିତ ଭାବେ ଗେଟିଂ ପୁନଃସ୍ଥାପନ କରେ ଏବଂ ପ୍ରସ୍ତୁତ ବୋଲି ଜଣାଏ।

## ଇଣ୍ଟରଫେସ୍

- `GracefulReload`, `LinuxReload` (କେବଳ Linux), `WarnReload`, `PlatformReload`, `platform()`: କ୍ରସ୍-ପ୍ଲାଟଫର୍ମ ଗ୍ରେସଫୁଲ୍ ରିଷ୍ଟାର୍ଟ ଟ୍ରେଟ୍ ଏବଂ ଡିଫଲ୍ଟ ଇନଷ୍ଟାନ୍ସ।
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: systemd ବିଜ୍ଞପ୍ତି ସନ୍ଦେଶ ପଠାଏ।
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: ଉତ୍ତରାଧିକାରୀ ଲିଷ୍ଟେନ୍ ଡିସ୍କ୍ରିପ୍ଟର ପାର୍ସ କରେ।
- `install()`, `poll()`, `take()`, `clear()`: `Signal::Reload` / `Signal::Shutdown` ପଞ୍ଜିକରଣ ଓ ବ୍ୟବହାର କରେ।
- `DrainGate`, `DrainGuard`: ନୂତନ କାର୍ଯ୍ୟ ପ୍ରବେଶ ଏବଂ ଡ୍ରେନ୍ ଅପେକ୍ଷା ନିୟନ୍ତ୍ରଣ କରେ।
- `reexec(bin_path, arg_li)`: ଲକ୍ଷ୍ୟ ଫାଇଲ୍ ଅଛି ବୋଲି ଯାଞ୍ଚ କରି ଇନ୍-ପ୍ଲେସ୍ ନୂତନ ବାଇନାରୀ ଚଲାଏ।

## ବ୍ୟବହାର ଡେମୋ

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // ବର୍ତ୍ତମାନ ପ୍ଲାଟଫର୍ମର ଗ୍ରେସଫୁଲ୍ ରିଷ୍ଟାର୍ଟ ଇମ୍ପ୍ଲିମେଣ୍ଟେସନ୍ ପାଆନ୍ତୁ (Linux ରେ systemd ସକ୍ରିୟ, ଅନ୍ୟ ପ୍ଲାଟଫର୍ମରେ ୱାର୍ଣ୍ଣିଂ ଫଲବ୍ୟାକ୍)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // ସିଗନାଲ୍ ଅନୁସାରେ ଗ୍ରେସଫୁଲ୍ ପୁନଃଲୋଡ୍ କିମ୍ବା ବନ୍ଦ ଡ୍ରେନ୍ କରନ୍ତୁ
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
