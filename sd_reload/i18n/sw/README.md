# sd_reload

Kitabu cha Rust tupu kinachotoa taarifa za systemd, uamilishaji wa soketi, ukamataji wa ishara, utoaji salama na ubadilishaji joto mahali pake.

Haihitaji kabisa `libsystemd` ya C, na inalingana na hali za uendeshaji za `Type=notify` na `ExecReload=kill -HUP $MAINPID`, hivyo baada ya kubadilisha atomiki faili la binari kwenye `/opt/bin`, hudhibiti kazi zilizokuwa njiani salama bila kupoteza `$MAINPID` na kubadilisha mahali pake kuelekea taswira mpya.

## Sifa

- Sifa za uendeshaji wa kati ya majukwaa: `GracefulReload` hujumuisha kwa namna moja ishara, taarifa za hali, vitambulisho vya kusikiliza na ubadilishaji joto mahali pake; Linux hutumia `LinuxReload`, huku majukwaa mengine yakitumia `WarnReload` kutoa onyo na kupuuza kwa utaratibu, na kisha utekelezaji mpya unaweza kuunganishwa kadiri inavyohitajika.
- `sd_notify` ya Rust tupu: inasaidia njia za kawaida na soketi za kibuni za Linux (zinaainishwa kwa alama `@`), na ikiwa `NOTIFY_SOCKET` haiwekwi, hurudisha `Ok(false)` kimyakimya.
- Taarifa kamili za hali: hutoa `notify_ready`, `notify_reloading` (ikiwa na `MONOTONIC_USEC`), `notify_stopping`, `notify_status` na `notify_watchdog`.
- Uchanganuzi wa uamilishaji wa soketi: huhakikisha `LISTEN_PID` na kuchanganua `LISTEN_FDS` na `LISTEN_FDNAMES`.
- Ukamataji salama wa ishara asinkroni: hukamata `SIGHUP` (kuupya upya) na `SIGTERM`/`SIGINT` (kuzima), huku kuzima kikipewa kipaumbele juu ya kuupya upya.
- Udhibiti wa utoaji salama: `DrainGate` huzuia kazi mpya baada ya utoaji kuanza, na husubiri `DrainGuard` zote ziachwe mahali pake au muda wa kusubiri uinde; hutoa mbinu za kupanga `reload_with_drain` na `shutdown_with_drain`.
- Ubadilishaji joto mahali pake: `reexec` hutumia `execve` kwenye Unix kupakia faili jipya la binari mahali pake huku ikihifadhi PID ya mchakato; ikiwa kushindwa, hurudisha udhibiti kwa utaratibu na kuripoti kuwa tayari.

## Vizio

- `GracefulReload`, `LinuxReload` (Linux pekee), `WarnReload`, `PlatformReload`, `platform()`: sifa za kuupya upya kwa utulivu kati ya majukwaa pamoja na toleo la utaratibu.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: hutuma ujumbe wa taarifa wa systemd.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: huchanganua vitambulisho vya kusikiliza vilivyorithishwa.
- `install()`, `poll()`, `take()`, `clear()`: hujisajili na kutumia `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard`: hudhibiti kuingia kwa kazi mpya na kusubiri utoaji ukamilike.
- `reexec(bin_path, arg_li)`: huhakikisha faili lengo lipo kisha hutekeleza faili jipya la binari mahali pake.

## Mfano wa matumizi

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Pata utekelezaji wa kuupya upya kwa
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Kufanya upakiaji upya wa amani au kuchuja kufunga kulingana na ishara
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
