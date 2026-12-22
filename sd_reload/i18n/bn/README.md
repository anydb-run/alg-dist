# sd_reload

সম্পূর্ণ Rust-এ বাস্তবায়িত systemd নোটিফিকেশন, সকেট অ্যাক্টিভেশন, সিগন্যাল ক্যাপচার, সৌজন্যপূর্ণ ড্রেইনিং এবং ইন-প্লেস হট-রিপ্লেসমেন্ট লাইব্রেরি।

`libsystemd`-এর কোনো C নির্ভরতা নেই; `Type=notify` এবং `ExecReload=kill -HUP $MAINPID` অপারেশনাল মোডের সঙ্গে সামঞ্জস্যপূর্ণ, ফলে `/opt/bin`-এ বাইনারি পরমাণুভাবে প্রতিস্থাপনের পরও সার্ভিসটি `$MAINPID` হারানো ছাড়াই চলমান অনুরোধগুলো নিরাপদে ড্রেইন করে ইন-প্লেস নতুন ইমেজে সুইচ করতে পারে।

## বৈশিষ্ট্য

- ক্রস-প্ল্যাটফর্ম অ্যাবস্ট্র্যাক্ট ট্রেইট: `GracefulReload` সিগন্যাল, স্টেটাস নোটিফিকেশন, লিসেনিং ডিসক্রিপ্টর এবং ইন-প্লেস হট-রিপ্লেসমেন্টকে একীভূতভাবে প্যাকেজ করে; Linux-এ `LinuxReload` ব্যবহার করে, অন্যান্য প্ল্যাটফর্মে ডিফল্টতে `WarnReload` ব্যবহার করে সতর্কতা দেখায় এবং প্রক্রিয়া বাদ দেয়, পরে প্রয়োজন অনুযায়ী নতুন বাস্তবায়ন যোগ করা যাবে।
- সম্পূর্ণ Rust-ভিত্তিক `sd_notify`: সাধারণ পাথ এবং Linux অ্যাবস্ট্র্যাক্ট সকেট (`@` প্রিফিক্স) উভয়ই সমর্থন করে; `NOTIFY_SOCKET` সেট না থাকলে নীরবে `Ok(false)` ফেরত দেয়।
- পূর্ণাঙ্গ স্টেটাস নোটিফিকেশন: `notify_ready`, `notify_reloading` (`MONOTONIC_USEC` সহ), `notify_stopping`, `notify_status` এবং `notify_watchdog` প্রদান করে।
- সকেট অ্যাক্টিভেশন বিশ্লেষণ: `LISTEN_PID` যাচাই করে এবং `LISTEN_FDS` ও `LISTEN_FDNAMES` বিশ্লেষণ করে।
- অ্যাসিঙ্ক্রোনাস ও সিগন্যাল-নিরাপদ ক্যাপচার: `SIGHUP` (রিলোড) এবং `SIGTERM`/`SIGINT` (শাটডাউন) ক্যাপচার করে; শাটডাউনের অগ্রাধিকার রিলোডের চেয়ে বেশি।
- সৌজন্যপূর্ণ ড্রেইনিং গেট: `DrainGate` ড্রেইনিং শুরুর পর নতুন টাস্ক প্রত্যাখ্যান করে এবং সব `DrainGuard` মুক্ত হওয়ার অপেক্ষা করে অথবা টাইমআউট ফেরত দেয়; `reload_with_drain` এবং `shutdown_with_drain` অর্কেস্ট্রেশন পদ্ধতি প্রদান করে।
- ইন-প্লেস হট-রিপ্লেসমেন্ট: `reexec` Unix-এ `execve` ব্যবহার করে ইন-প্লেস নতুন বাইনারি লোড করে প্রসেস PID বজায় রাখে; ব্যর্থ হলে স্বয়ংক্রিয়ভাবে গেট পুনরুদ্ধার করে এবং রেডি নোটিফিকেশন পাঠায়।

## ইন্টারফেস

- `GracefulReload`, `LinuxReload` (শুধু Linux), `WarnReload`, `PlatformReload`, `platform()`: ক্রস-প্ল্যাটফর্ম সৌজন্যপূর্ণ রিস্টার্ট ট্রেইট এবং ডিফল্ট ইনস্ট্যান্স।
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: systemd নোটিফিকেশন বার্তা পাঠায়।
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: ইনহেরিট করা লিসেনিং ডিসক্রিপ্টর বিশ্লেষণ করে।
- `install()`, `poll()`, `take()`, `clear()`: `Signal::Reload` / `Signal::Shutdown` রেজিস্টার এবং কনজিউম করে।
- `DrainGate`, `DrainGuard`: নতুন টাস্কের প্রবেশ নিয়ন্ত্রণ এবং ড্রেইনিং অপেক্ষা পরিচালনা করে।
- `reexec(bin_path, arg_li)`: লক্ষ্য ফাইলের অস্তিত্ব যাচাই করে ইন-প্লেস নতুন বাইনারি এক্সিকিউট করে।

## ব্যবহারের উদাহরণ

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // বর্তমান প্ল্যাটফর্মের সৌজন্যপূর্ণ রিস্টার্ট বাস্তবায়ন পান (Linux-এ systemd সক্রিয়, অন্যান্য প্ল্যাটফর্মে সতর্কতা সহ ফলব্যাক)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // সিগন্যাল অনুযায়ী সৌজন্যপূর্ণ রিলোড বা শাটডাউন ড্রেইনিং পরিচালনা করুন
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
