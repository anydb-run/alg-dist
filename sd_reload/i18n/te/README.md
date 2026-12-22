# sd_reload

పూర్తిగా Rustలో అమలు చేసిన systemd నోటిఫికేషన్, సాకెట్ యాక్టివేషన్, సిగ్నల్ క్యాప్చర్, ఎలిగెంట్ డ్రెయిన్ మరియు ఇన్-ప్లేస్ హాట్-రీప్లేస్‌మెంట్ లైబ్రరీ.

`libsystemd` C నిర్భరత లేదు, `Type=notify` మరియు `ExecReload=kill -HUP $MAINPID` ఆపరేషన్ మోడ్‌లకు అనుగుణం; `/opt/bin`లో బైనరీని అటామిక్‌గా మార్చిన తర్వాత, `$MAINPID`ను కోల్పోకుండా ప్రసారంలో ఉన్న అభ్యర్థనలను సురక్షితంగా డ్రెయిన్ చేసి, ఇన్-ప్లేస్‌లో కొత్త ఇమేజ్‌కు మారుతుంది.

## లక్షణాలు

- క్రాస్-ప్లాట్‌ఫామ్ యాబ్‌స్ట్రాక్షన్ లక్షణం: `GracefulReload` సిగ్నల్‌లు, స్థితి నోటిఫికేషన్‌లు, లిసెన్‌డ్ ఫైల్ డిస్క్రిప్టర్‌లు మరియు ఇన్-ప్లేస్ హాట్-రీప్లేస్‌మెంట్‌లను ఏకీకృతంగా ప్యాకేజ్ చేస్తుంది; Linuxలో `LinuxReload`ను ఉపయోగిస్తుంది, ఇతర ప్లాట్‌ఫామ్‌లలో హెచ్చరికలను అవుట్‌పుట్ చేసి దాన్ని స్కిప్ చేసేందుకు డీఫాల్ట్‌గా `WarnReload`ను ఉపయోగిస్తుంది; తర్వాత అవసరానుసారం కొత్త అమలులను జోడించవచ్చు.
- పూర్తిగా Rustలోని `sd_notify`: సాధారణ పాత్‌లతో పాటు Linux అబ్‌స్ట్రాక్ట్ సాకెట్‌లను (`@` ప్రీఫిక్స్) మద్దతు ఇస్తుంది; `NOTIFY_SOCKET` సెట్ చేయనప్పుడు నిశ్శబ్దంగా `Ok(false)`ను తిరిగిస్తుంది.
- సంపూర్ణ స్థితి నోటిఫికేషన్‌లు: `notify_ready`, `notify_reloading` (`MONOTONIC_USEC`తో సహా), `notify_stopping`, `notify_status` మరియు `notify_watchdog`లను అందిస్తుంది.
- సాకెట్ యాక్టివేషన్ పార్సింగ్: `LISTEN_PID`ను ధృవీకరించి, `LISTEN_FDS` మరియు `LISTEN_FDNAMES`లను పార్స్ చేస్తుంది.
- అసింక్రనస్ సిగ్నల్ సురక్షిత క్యాప్చర్: `SIGHUP` (రీలోడ్) మరియు `SIGTERM`/`SIGINT` (షట్‌డౌన్)లను క్యాప్చర్ చేస్తుంది; షట్‌డౌన్‌కు రీలోడ్‌కంటే ఎక్కువ ప్రాధాన్యం ఉంటుంది.
- ఎలిగెంట్ డ్రెయిన్ గేటింగ్: `DrainGate` డ్రెయిన్‌ అయిన తర్వాత కొత్త టాస్క్‌లను తిరస్కరించి, అన్ని `DrainGuard`లు విడుదలయ్యే వరకు వేచి ఉంటుంది లేదా టైమ్‌అవుట్‌ను తిరిగిస్తుంది; `reload_with_drain` మరియు `shutdown_with_drain` ఆర్కెస్ట్రేషన్ మెథడ్‌లను అందిస్తుంది.
- ఇన్-ప్లేస్ హాట్-రీప్లేస్‌మెంట్: `reexec` Unixలో `execve` ద్వారా కొత్త బైనరీని ఇన్-ప్లేస్‌లో లోడ్ చేసి ప్రాసెస్ PIDను కాపాడుతుంది; విఫలమైనప్పుడు గేట్‌ను స్వయంచాలకంగా పునరుద్ధరించి, రెడీ స్థితిని నివేదిస్తుంది.

## ఇంటర్

- `GracefulReload` , `LinuxReload`（Linuxలో మాత్రమే）, `WarnReload` , `PlatformReload` , `platform()` : క్రాస్-ప్లాట్‌ఫారం సున్నితపునఃప్రారంభం లక్షణాలు మరియు డిఫాల్ట్ ఉదాహరణలు.
- `notify_raw(state)` , `notify_ready()` , `notify_reloading()` , `notify_stopping()` , `notify_status(text)` , `notify_watchdog()` : systemd హెచ్చరింపు సందేశాలను పంపడం.
- `listen_fd_li()` , `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)` : వారసత్వపరంగా పొందిన లిస్టింగ్ డిస్క్రిప్టర్లను విశ్లేషించడం.
- `install()` , `poll()` , `take()` , `clear()` : `Signal::Reload` / `Signal::Shutdown` ను నమోదు చేయడం మరియు వినియోగించడం.
- `DrainGate` , `DrainGuard` : కొత్త టాస్క్ ప్రవేశాన్ని నియంత్రించడం మరియు ఖాళీచేత ఆచూకి.
- `reexec(bin_path, arg_li)` : లక్ష్య ఫైల్ ఉందో అని నిర్ధారించిన తర్వాత అదే స్థానంలో కొత్త బైనరీని అమలు చేయడం.

## ఉపయోగ ప్రదర్శన

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // ప్రస్తుత ప్లాట్‌ఫారంలో సున్నితపునఃప్రారంభం అమలును పొందడం (Linux లో systemd ని సక్రియం చేస్తుంది, ఇతర ప్లాట్‌ఫారాలలో హెచ్చరింపుతో తిరుగు)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // సిగ్నల్ ప్రకారం సున్నితపునఃప్రారంభం లేదా ఆపేత ఖాళీచేత అమలు చేయడం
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
