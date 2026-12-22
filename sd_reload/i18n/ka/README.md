# sd_reload

სრულად Rust-ში განხორციელებული ლიბრარია systemd-ის შეტყობინებების, სოკეტის აქტივაციის, სიგნალების დაჭერის, ელეგანტური დრენაჟისა და ადგილზე ცხელი ჩანაცვლებისთვის.

`libsystemd`-ის C-დამოკიდებულებების გარეშე; მორგებულია `Type=notify`-ისა და `ExecReload=kill -HUP $MAINPID` ოპერაციულ რეჟიმებზე, რაც საშუალებას აძლევს სერვისს, `/opt/bin`-ში ბაინარის ატომური ჩანაცვლების შემდეგ, `$MAINPID`-ის დაკარგვის გარეშე უსაფრთხოდ დაასრულოს მიმდინარე მოთხოვნები და ადგილზე გადაირთოს ახალ იმიჯზე.

## მახასიათებლები

- კროსპლატფორმული აბსტრაქტული ტრეტი: `GracefulReload` ერთიანად აკრავს სიგნალებს, მდგომარეობის შეტყობინებებს, მოსმენის დესკრიპტორებსა და ადგილზე ცხელ ჩანაცვლებას; Linux-ზე გამოიყენება `LinuxReload`, სხვა პლატფორმებზე კი დეფაულტურად `WarnReload` გამოიყენება — გამოსცემს გაფრთხილებას და ოპერაციას გამოტოვებს; მოგვიანებით შესაძლებელია ახალი იმპლემენტების საჭიროებისამებრ მუხტვა.
- სუფთა Rust-ის `sd_notify`: მხარს უჭერს ჩვეულებრივ გზებსა და Linux-ის აბსტრაქტულ სოკეტებს (`@` პრეფიქსით); თუ `NOTIFY_SOCKET` არ არის დაყენებული, ჩუმად უბრუნდება `Ok(false)`-ით.
- მდგომარეობის სრული შეტყობინებები: შეიცავს `notify_ready`, `notify_reloading` (ჩართულია `MONOTONIC_USEC`), `notify_stopping`, `notify_status` და `notify_watchdog`.
- სოკეტის აქტივაციის განპარტკება: ადასტურებს `LISTEN_PID`-ს და აკეთებს `LISTEN_FDS`-ისა და `LISTEN_FDNAMES`-ის განპარტკებას.
- ასინქრონული, სიგნალის უსაფრთხო დაჭერა: იჭერს `SIGHUP`-ს (გადმოტვირთვა) და `SIGTERM`/`SIGINT`-ს (გამორთვა); გამორთვის პრიორიტეტი გადატვირთვასზე უფრო მაღალია.
- ელეგანტური დაცლის კონტროლი: `DrainGate` უარყოფს დაცლის შემდეგ მიღებულ ახალ დავალებებს და ელოდება, სანამ ყველა `DrainGuard` გათავისუფლდება ან ვადის გასვლაზე უბრუნდება; გთავაზობთ `reload_with_drain` და `shutdown_with_drain` ორგანიზების მეთოდებს.
- ადგილზე ცხელი ჩანაცვლება: `reexec` Unix-ზე `execve`-ს მეშვეობით ადგილზე ატვირთავს ახალ ბინარულ ფაილს და ინარჩუნებს პროცესის PID-ს; წარუმატებლობის შემთხვევაში ავტომატურად აღადგენს კონტროლს

## ინტერფეისი

- `GracefulReload`、`LinuxReload`（მხოლოდ Linux-ზე）、`WarnReload`、`PlatformReload`、`platform()`：კროსპლატფორმული მყისიერი გადატვირთვის მახასიათებლები და ნადაბადე ინსტანსები。
- `notify_raw(state)`、`notify_ready()`、`notify_reloading()`、`notify_stopping()`、`notify_status(text)`、`notify_watchdog()`：systemd-ის შეტყობინებების გაგზავნა.
- `listen_fd_li()`、`parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`：მემკვიდრეობით მიღებული მოსმენის ფაილის დისკრიპტორების გაანალიზება.
- `install()`、`poll()`、`take()`、`clear()`：`Signal::Reload` / `Signal::Shutdown`-ის რეგისტრაცია და მოხმარება.
- `DrainGate`、`DrainGuard`：ახალი დავალებების მიღების კონტროლი და დაცლის მოლოდინი.
- `reexec(bin_path, arg_li)`：მიზნობრივი ფაილის არსებობის შემოწმების შემდეგ ახალი ბინარული ფაილის ადგილზე შესრულება.

## გამოყენების დემონსტრაცია

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // მიმდინარე პლატფორმის უბრკოდო გადატვირთვის განხორციელების მიღება (Linux-ზე systemd-ის ჩართვა, დანარჩენ პლატფორმებზე გაფრთხილებით უკუგდება)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // სიგნალის მიხედვით უბრკოდო ხელახლა ჩატვირთვის ან გამორთვის დაცლის შესრულება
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
