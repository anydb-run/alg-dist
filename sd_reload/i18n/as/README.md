# sd_reload

সম্পূৰ্ণ Rust-ত বাস্তৱায়িত systemd নোটিফিকেচন, ছকেট এক্টিভেশ্যন, সংকেত গ্ৰহণ, সৌম্য ড্ৰেইন আৰু ইন

শূন্য `libsystemd` C নিৰ্ভৰতা, `Type=notify` আৰু `ExecReload=kill -HUP $MAINPID` অপাৰেশন-ৰক্ষণাবেক্ষণ মোডৰ সৈতে সামঞ্জস্য, সেৱাটোৱে `/opt/bin`-ত বাইনেৰী এটমিকভাৱে প্ৰতিস্থাপন কৰাৰ পিছত `$MAINPID` হেৰুওৱা নোহোৱাকৈ নিৰাপদে চলমান অনুৰোধ খালী কৰি একে ঠাইত নতুন ইমেজলৈ সলনি কৰিব পাৰে।

## বৈশিষ্ট্য

- ক্ৰছ-প্লেটফৰ্ম এবষ্ট্ৰেকশ্বন ফীচাৰ: `GracefulReload`-এ সংকেত, অৱস্থা সংবাদ, লিছেনিং ডেস্ক্ৰিপ্টৰ আৰু একে ঠাইত হট ৰিপ্লেচমেণ্টক একৰূপে আগবাঢ়ায়; Linux-ত `LinuxReload` ব্যৱহাৰ কৰা হয়, আন প্লেটফৰ্মত মুখ্যাৰ্থত `WarnReload` ব্যৱহাৰ কৰি সতৰ্কবাণী প্ৰদৰ্শন কৰি পদক্ষেপ এৰি যায়, পিছত প্ৰয়োজন অনুসৰি নতুন কাৰ্যকৰীকৰণ সংযোগ কৰিব পাৰি।
- বিশুদ্ধ Rust `sd_notify`: সাধাৰণ পাথ আৰু Linux এবষ্ট্ৰেক্ট ছকেট (`@` উপসৰ্গ) দুয়োটাকে সমৰ্থন কৰে; `NOTIFY_SOCKET` সেট কৰা নাথাকিলে নিৰবে `Ok(false)` ঘূৰাই দিয়ে।
- সম্পূৰ্ণ অৱস্থা সংবাদ: `notify_ready`, `notify_reloading` (`MONOTONIC_USEC` সৈতে), `notify_stopping`, `notify_status` আৰু `notify_watchdog` প্ৰদান কৰে।
- ছকেট সক্ৰিয়কৰণ বিশ্লেষণ: `LISTEN_PID` পৰীক্ষা কৰে আৰু `LISTEN_FDS` আৰু `LISTEN_FDNAMES` বিশ্লেষণ কৰে।
- এছিংক্ৰাছ সংকেত-নিৰাপদ গ্ৰহণ: `SIGHUP` (পুনৰ লোড) আৰু `SIGTERM`/`SIGINT` (বন্ধ) গ্ৰহণ কৰে; বন্ধৰ অগ্ৰাধিকাৰ পুনৰ লোডতকৈ ওপৰত।
- সৌম্যভাৱে খালী কৰাৰ গেট: `DrainGate`-এ খালী কৰাৰ পিছত নতুন কাম স্বীকাৰ নকৰে আৰু সকলো `DrainGuard` মুক্ত হোৱালৈ বা টাইমআউট ঘূৰি অহালৈ অপেক্ষা কৰে; `reload_with_drain` আৰু `shutdown_with_drain` অৰ্কেষ্ট্ৰেচন পদ্ধতি প্ৰদান কৰে।
- একে ঠাইত হট ৰিপ্লেচমেণ্ট: `reexec`-এ Unix-ত `execve`-ৰ জৰিয়তে একে ঠাইত নতুন বাইনেৰী লোড কৰি প্ৰক্ৰিয়াৰ PID ৰাখে, ব্যর্থ হ'লে স্বয়ংক্ৰিয়ভাৱে গেট পুনৰুদ্ধাৰ কৰি প্ৰস্তুতিৰ অৱস্থা জাৰী কৰে।

## ইণ্টাৰফেচ

- `GracefulReload`, `LinuxReload` (মুখ্যাৰ্থ Linux), `WarnReload`, `PlatformReload`, `platform()`: ক্ৰছ-প্লেটফৰ্ম সৌম্য পুনৰ আৰম্ভ কৰাৰ ফীচাৰ আৰু মুখ্যাৰ্থ ইনষ্টেন্স।
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: systemd সংবাদ পটনি প্ৰেৰণ কৰে।
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: উত্তৰাধিকাৰী হিচাপে পোৱা লিছেনিং ডেস্ক্ৰিপ্টৰ বিশ্লেষণ কৰে।
- `install()`、`poll()`、`take()`、`clear()`：`Signal::Reload` / `Signal::Shutdown` পঞ্জীয়ন আৰু গ্ৰহণ কৰা।
- `DrainGate`、`DrainGuard`：নতুন কাৰ্যৰ প্ৰৱেশ নিয়ন্ত্ৰণ আৰু ড্ৰেইন অপেক্ষা কৰা।
- `reexec(bin_path, arg_li)`：লক্ষ্য ফাইলটো আছে নে নাই পৰীক্ষা কৰি একে ঠাইতে নতুন বাইনেৰী চলোৱা।

## ব্যৱহাৰৰ প্ৰদৰ্শন

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // বৰ্তমান প্লেটফৰ্মৰ সৌম্য পুনৰাৰম্ভণৰ বাস্তবায়ন লাভ কৰা（Linux-ত systemd সক্ৰিয় কৰা, বাকী প্লেটফৰ্মত সতৰ্কবাণী দি পিছুৱাই যোৱা）
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // সংকেত অনুসৰি সৌম্য পুনৰ লোড অথবা বন্ধ কৰি খালী কৰা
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
