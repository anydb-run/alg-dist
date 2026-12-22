# sd_reload

Զուտ Rust-ով իրականացված systemd-ի ծանուցումների, սոկետային ակտիվացման, ազդանշանների բռնագրավման, կոկիկ դատարկման և տեղում տաք փոխարինման գրադարան։

Զրոյական կախվածություն `libsystemd` C-ից, համատեղելի `Type=notify` և `ExecReload=kill -HUP $MAINPID` շահագործման ռեժիմների հետ, ինչը թույլ է տալիս ծառայությանը `/opt/bin`-ում բինար ֆայլի ատոմային փոխարինումից հետո առանց `$MAINPID`-ը կորցնելու ապահով դատարկել ընթացքի մեջ գտնվող հարցումները և տեղում անցնել նոր պատկերին։

## Հատկություններ

- Խաչաձև հարթակային աբստրակցիայի հատկանիշներ. `GracefulReload`-ը միասնականորեն փաթեթավորում է ազդանշանները, վիճակի ծանուցումները, լսողական դեսկրիպտորները և տեղում տաք փոխարինումը. Linux-ում օգտագործվում է `LinuxReload`-ը, մյուս հարթակներում լռելյայն օգտագործվում է `WarnReload`-ը՝ նախազգուշացում արձակելու և բաց թողնելու համար, հետագայում կարելի է ըստ անհրաժեշտության կցել նոր իրականացումներ։
- Զուտ Rust `sd_notify`. աջակցում է սովորական ուղիներին և Linux-ի աբստրակտ սոկետներին (`@` նախածանցով), `NOTIFY_SOCKET`-ի չսահմանված լինելու դեպքում լուռ վերադարձնում է `Ok(false)`։
- Վիճակի ամբողջական ծանուցումներ. առաջարկում է `notify_ready`, `notify_reloading` (ներառյալ `MONOTONIC_USEC`), `notify_stopping`, `notify_status` և `notify_watchdog`։
- Սոկետային ակտիվացման վերլուծություն. ստուգում է `LISTEN_PID`-ը և վերլուծում `LISTEN_FDS`-ն ու `LISTEN_FDNAMES`-ը։
- Ասինխրոն ազդանշանների ապահով բռնագրավում. բռնագրավում է `SIGHUP`-ը (վերբեռնում) և `SIGTERM`/`SIGINT`-ը (անջատում), անջատման առաջնահերթությունը բարձր է վերբեռնումից։
- Կոկիկ դատարկման դարպաս. `DrainGate`-ը մերժում է դատարկումից հետո եկած նոր առաջադրանքները, սպասում բոլոր `DrainGuard`-երի ազատմանը կամ վերադարձնում ժամանակի սպառում. առաջարկում է `reload_with_drain` և `shutdown_with_drain` կազմակերպման մեթոդներ։
- Տեղում տաք փոխարինում. `reexec`-ը Unix-ում `execve`-ի միջոցով տեղում բեռնում է նոր բինար ֆայլը և պահպանում պրոցեսի PID-ը, ձախողման դեպքում ինքնաբերաբար վերականգնում է դարպասը և հայտնում պատրաստության մասին։

## Ինտերֆեյսներ

- `GracefulReload`, `LinuxReload` (միայն Linux), `WarnReload`, `PlatformReload`, `platform()`. խաչաձև հարթակային կոկիկ վերագործարկման հատկանիշներ և լռելյայն օրինակներ։
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`. systemd-ի ծանուցման հաղորդագրությունների ուղարկում։
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`. ժառանգված լսողական դեսկրիպտորների վերլուծություն։
- `install()`, `poll()`, `take()`, `clear()`. `Signal::Reload` / `Signal::Shutdown`-ի գրանցում և սպառում։
- `DrainGate`, `DrainGuard`. նոր առաջադրանքների ընդունման և դատարկման սպասման կառավարում։
- `reexec(bin_path, arg_li)`. ստուգում է թիրախային ֆայլի առկայությունը և տեղում գործարկում նոր բինար ֆայլը։

## Օգտագործման ցուցադրություն

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Ստանալ ընթացիկ հարթակի կոկիկ վերագործարկման իրականացումը (Linux-ում միացնում է systemd-ը, մյուս հարթակներում՝ նախազգուշացումով հետանցում)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Ըստ ազդանշանի կատարել կոկիկ վերբեռնում կամ անջատման դատարկում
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
