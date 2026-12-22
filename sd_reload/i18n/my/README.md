# sd_reload

Rust ဖြင့်သက်သက်အပြည့်ရေးသားထားသော systemd notification၊ socket activation၊ signal capture၊ graceful drain နှင့် in-place hot replacement library။

`libsystemd` C dependency မပါဘဲ `Type=notify` နှင့် `ExecReload=kill -HUP $MAINPID` operational patterns များနှင့် ကိုက်ညီအောင် design လုပ်ထားပြီး၊ `/opt/bin` တွင် binary ကို atomically အစားထိုးပြီးနောက် `$MAINPID` မဆုံးရှုံးဘဲ in-flight request များကို လုံခြုံစွာ drain လုပ်ကာ အရပ်မှာ new image သို့ လှိုက်နိုင်သည်။

## ဂုဏ်သတ္တိများ

- Cross-platform abstraction trait — `GracefulReload` သည် signal၊ state notification၊ listen descriptor နှင့် in-place hot replacement တို့ကို တစ်နေရာတည်းတွင် ပေါင်းစပ်ဝrapped လုပ်ထားသည်။ Linux တွင် `LinuxReload` ကို အသုံးပြုပြီး၊ အခြား platforms တွင် default အဖြစ် `WarnReload` ကို သုံးကာ warning ထုတ်ပြီး skip လုပ်သည်။ နောက်ပိုင်း လိုအပ်ပါက implementations များကို ပါဝင်စေနိုင်သည်။
- Pure Rust `sd_notify` — usual path နှင့် Linux abstract socket (`@` prefix) နှစ်မျိုးလုံးကို support လုပ်ပြီး၊ `NOTIFY_SOCKET` မသတ်မှတ်ထားလျှင် ငြိမ့်သောအပြင် `Ok(false)` ကို ဆက်သွယ်ပေးသည်။
- Complete state notifications — `notify_ready`၊ `notify_reloading` (`MONOTONIC_USEC` ပါဝင်)၊ `notify_stopping`၊ `notify_status` နှင့် `notify_watchdog` များကို ရရှိနိုင်သည်။
- Socket activation parsing — `LISTEN_PID` ကို validate လုပ်ပြီး `LISTEN_FDS` နှင့် `LISTEN_FDNAMES` များကို parse လုပ်သည်။
- အချိန်မတူညီသော အချက်ပြမှုများကို ဘေးကင်းစွာ ဖမ်းယူခြင်း：`SIGHUP`（ပြန်လည်တင်ခြင်း）နှင့် `SIGTERM`/`SIGINT`（ပိတ်ခြင်း）တို့ကို ဖမ်းယူပြီး၊ ပိတ်ခြင်း၏ ဦးစားပေးအဆင့်သည် ပြန်လည်တင်ခြင်းထက် မြင့်မားသည်။
- သင့်လျော်စွာ ဖယ်ရှားရန် ဂိတ်ထိန်းချုပ်ခြင်း：`DrainGate` သည် ဖယ်ရှားပြီးနောက် အလုပ်အသစ်များကို ငြင်းပယ်ပြီး `DrainGuard` အားလုံး လွှတ်မြောက်သည်အထိ သို့မဟုတ် အချိန်ကုန်ဆုံးမှုကို ပြန်ပေးသည်အထိ စောင့်ဆိုင်းသည်။ `reload_with_drain` နှင့် `shutdown_with_drain` စီစဉ်ဆောင်ရွက်မှုနည်းလမ်းများကို ပံ့ပိုးပေးသည်။
- နေရာတည်းတွင် လည်ပတ်နေစဉ် အစားထိုးခြင်း：`reexec` သည် Unix တွင် `execve` ဖြင့် နေရာတည်းတွင် binary အသစ်ကို တင်ပြီး လုပ်ငန်းစဉ် PID ကို ထိန်းသိမ်းထားသည်။ မအောင်မြင်ပါက ဂိတ်ထိန်းချုပ်မှုကို အလိုအလျောက် ပြန်လည်ရယူပြီး အဆင်သင့်ဖြစ်ကြောင်း အစီရင်ခံသည်။

## အင်တာဖေ့စ်

- `GracefulReload`、`LinuxReload`（Linux တွင်သာ）、`WarnReload`、`PlatformReload`、`platform()`：ပလက်ဖောင်းဖြတ်ကျော် သင့်လျော်စွာ ပြန်လည်စတင်နိုင်သည့် trait နှင့် မူလဥပမာ။
- `notify_raw(state)`、`notify_ready()`、`notify_reloading()`、`notify_stopping()`、`notify_status(text)`、`notify_watchdog()`：systemd အသိပေးမှု စာတိုများကို ပို့ဆောင်သည်။
- `listen_fd_li()`、`parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`：အမွေဆင့်ခံထားသော နားထောင်မှု descriptor များကို ခွဲခြမ်းစိတ်ဖြာသည်။
- `install()`、`poll()`、`take()`、`clear()`：`Signal::Reload` / `Signal::Shutdown` ကို မှတ်ပုံတင်ခြင်းနှင့် သုံးစွဲခြင်း။
- `DrainGate`、`DrainGuard`：အလုပ်အသစ်များ ဝင်ခွင့်နှင့် ဖယ်ရှားစောင့်ဆိုင်းမှုကို ထိန်းချုပ်သည်။
- `reexec(bin_path, arg_li)`：ပစ်မှတ်ဖိုင် တည်ရှိကြောင်း စစ်ဆေးပြီးနောက် နေရာတည်းတွင် binary အသစ်ကို လုပ်ဆောင်သည်။

## အသုံးပြုမှု သရုပ်ပြခြင်း

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // လက်ရှိပလက်ဖောင်း၏ သင့်လျော်စွာ ပြန်လည်စတင်နိုင်သည့် အကောင်အထည်ဖော်မှုကို ရယူခြင်း (Linux တွင် systemd ကို ဖွင့်ပြီး၊ အခြားပလက်ဖောင်းများတွင် သတိပေးပြီး အစားထိုးရွေးချယ်မှုသို့ ပြန်လည်ဆုတ်ခွာသည်)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // အချက်ပြမှုအလိုက် သင့်လျော်စွာ ပြန်လည်တင်ခြင်း သို့မဟုတ် ပိတ်ခြင်းအတွက် ဖယ်ရှားခြင်းကို လုပ်ဆောင်သည်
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
