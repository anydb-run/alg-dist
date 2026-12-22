# sd_reload

पूर्णपणे Rust मध्ये कार्यान्वित systemd सूचना, सॉकेट सक्रियीकरण, सिग्नल कैप्चर, सौम्य ड्रेनेज आणि इन-प्लेस हॉट-रिप्लेसमेंट लायब्ररी.

`libsystemd` चे C अवलंबित्व शून्य; `Type=notify` आणि `ExecReload=kill -HUP $MAINPID` परिचालन पद्धतींशी सुसंगत — `/opt/bin` मध्ये बाइनरीचे अणु-संवर्धन केल्यानंतर, `$MAINPID` गमावल्याशिवाय प्रलंबित विनंत्या सुरक्षितपणे ड्रेन करून इन-प्लेस नवीन इमेजवर स्विच करते.

## वैशिष्ट्ये

- क्रॉस-प्लॅटफॉर्म एब्स्ट्रॅक्शन ट्रेट: `GracefulReload` सिग्नल, स्थिती सूचना, लिसनर डिस्क्रिप्टर आणि इन-प्लेस हॉट-रिप्लेसमेंट एकत्रित एंकेपसल करते; Linux साठी `LinuxReload` वापरले जाते, इतर प्लॅटफॉर्मवर डीफॉल्टने `WarnReload` चेतावणी प्रदर्शित करून पुढे जाते; भविष्यात आवश्यकतेनुसार नवीन अंमलबजावण्या जोडता येतील.
- शुद्ध Rust `sd_notify`: सामान्य पथ आणि Linux अॅब्सट्रॅक्ट सॉकेट्स (`@` प्रेफिक्स) समर्थित; `NOTIFY_SOCKET` सेट नसल्यास शांतपणे `Ok(false)` परत करते.
- संपूर्ण स्थिती सूचना: `notify_ready`, `notify_reloading` (`MONOTONIC_USEC` सह), `notify_stopping`, `notify_status` आणि `notify_watchdog` उपलब्ध.
- सॉकेट सक्रियीकरण विश्लेषण: `LISTEN_PID` ची पडताळणी करून `LISTEN_FDS` आणि `LISTEN_FDNAMES` विश्लेषित करते.
- अ-चलनीय सिग्नल-सुरक्षित कैप्चर: `SIGHUP` (पुनर्लोड) आणि `SIGTERM`/`SIGINT` (शटडाउन) कैप्चर करते; शटडाउनचे प्राधान्य पुनर्लोडपेक्षा जास्त.
- सौम्य ड्रेनेज गेटिंग: `DrainGate` ड्रेनेजनंतर नवीन कार्ये नाकारते, सर्व `DrainGuard` रिलीज होण्याची किंवा टाइमआउट येण्याची वाट पाहते; `reload_with_drain` आणि `shutdown_with_drain` समन्वय पद्धती उपलब्ध.
- इन-प्लेस हॉट-रिप्लेसमेंट: `reexec` यूनिक्सवर `execve` द्वारे नवीन बाइनरी इन-प्लेस लोड करून प्रक्रियेचा PID जतन करते; अपयश झाल्यास गेट स्वयंचलितपणे पुनर्स्थापित करून रेडी सूचना देते.

## इंटरफेस

- `GracefulReload`, `LinuxReload` (फक्त Linux), `WarnReload`, `PlatformReload`, `platform()`: क्रॉस-प्लॅटफॉर्म सौम्य पुनरारंभ ट्रेट आणि डीफॉल्ट इन्स्टन्स.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: systemd सूचना संदेश पाठवते.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: वारशाने मिळालेले लिसनर डिस्क्रिप्टर विश्लेषित करते.
- `install()`, `poll()`, `take()`, `clear()`: `Signal::Reload` / `Signal::Shutdown` नोंदणी आणि उपभोग.
- `DrainGate`, `DrainGuard`: नवीन कार्यांचा प्रवेश नियंत्रण आणि ड्रेनेज प्रतीक्षा.
- `reexec(bin_path, arg_li)`: लक्ष्य फाइल अस्तित्वात आहे याची पडताळणी केल्यानंतर नवीन बाइनरी इन-प्लेस चालवते.

## वापरा

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // सध्याच्या प्लॅटफॉर्मची सौम्य पुनरारंभाची अंमलबजावणी मिळवा (Linux मध्ये systemd सुरू करा, इतर प्लॅटफॉर्मवर इशारा देऊन परत फिरा)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // सिग्नलनुसार सौम्य पुनर्लोड किंवा थांबवताना drenage करा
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
