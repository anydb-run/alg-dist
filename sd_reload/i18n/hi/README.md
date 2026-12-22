# sd_reload

शुद्ध Rust में कार्यान्वित systemd सूचना, सॉकेट सक्रियण, सिग्नल कैप्चर, ग्रेसफुल ड्रेनेज और इन-प्लेस हॉट-रिप्लेसमेंट लाइब्रेरी।

`libsystemd` पर शून्य C निर्भरता, `Type=notify` और `ExecReload=kill -HUP $MAINPID` ऑपरेशन मोड के अनुकूल, जिससे सेवा `/opt/bin` में बाइनरी को परमाणु रूप से बदलने के बाद `$MAINPID` खोए बिना प्रगति में मौजूद अनुरोधों को सुरक्षित रूप से ड्रेन कर सकती है और नई इमेज में इन-प्लेस स्विच कर सकती है।

## विशेषताएँ

- क्रॉस-प्लेटफ़ॉर्म एब्स्ट्रैक्शन विशेषता: `GracefulReload` सिग्नल, स्टेटस नोटिफ़िकेशन, लिसनिंग डिस्क्रिप्टर और इन-प्लेस हॉट-रिप्लेसमेंट को एकीकृत रूप से पैकेज करता है; Linux पर `LinuxReload` का उपयोग होता है, जबकि अन्य प्लेटफ़ॉर्म डिफ़ॉल्ट रूप से चेतावनी आउटपुट करने और इसे स्किप करने के लिए `WarnReload` का उपयोग करते हैं; भविष्य में ज़रूरत के अनुसार नए कार्यान्वयन जोड़े जा सकते हैं।
- शुद्ध Rust `sd_notify`: सामान्य पाथ और Linux एब्स्ट्रैक्ट सॉकेट (`@` प्रीफ़िक्स) दोनों का समर्थन करता है; `NOTIFY_SOCKET` सेट नहीं होने पर चुपचाप `Ok(false)` लौटाता है।
- पूर्ण स्टेटस नोटिफ़िकेशन: `notify_ready`, `notify_reloading` (`MONOTONIC_USEC` सहित), `notify_stopping`, `notify_status` और `notify_watchdog` प्रदान करता है।
- सॉकेट एक्टिवेशन पार्सिंग: `LISTEN_PID` को सत्यापित करता है और `LISTEN_FDS` तथा `LISTEN_FDNAMES` को पार्स करता है।
- एसिंक्रोनस सिग्नल-सुरक्षित कैप्चर: `SIGHUP` (रीलोड) और `SIGTERM`/`SIGINT` (शटडाउन) को कैप्चर करता है; शटडाउन को रीलोड की तुलना में उच्च प्राथमिकता है।
- ग्रेसफुल ड्रेनेज गेट: `DrainGate` ड्रेनेज के बाद नए टास्क को अस्वीकार करता है और सभी `DrainGuard` के रिलीज़ होने या टाइमआउट लौटने तक प्रतीक्षा करता है; `reload_with_drain` और `shutdown_with_drain` ऑर्केस्ट्रेशन मेथड प्रदान करता है।
- इन-प्लेस हॉट-रिप्लेसमेंट: `reexec` Unix पर `execve` के माध्यम से नई बाइनरी को इन-प्लेस लोड करता है और प्रोसेस PID बनाए रखता है; विफलता पर यह स्वचालित रूप से गेट को रिस्टोर करता है और रेडी की सूचना देता है।

## इंटरफ़ेस

- `GracefulReload`, `LinuxReload` (केवल Linux), `WarnReload`, `PlatformReload`, `platform()`: क्रॉस-प्लेटफ़ॉर्म ग्रेसफुल रीस्टार्ट विशेषताएँ और डिफ़ॉल्ट इंस्टेंस।
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: systemd नोटिफ़िकेशन संदेश भेजते हैं।
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: इनहेरिट किए गए लिसनिंग डिस्क्रिप्टर को पार्स करते हैं।
- `install()`, `poll()`, `take()`, `clear()`: `Signal::Reload` / `Signal::Shutdown` को रजिस्टर और कंज़्यूम करते हैं।
- `DrainGate`, `DrainGuard`: नए टास्क के प्रवेश और ड्रेनेज प्रतीक्षा को नियंत्रित करते हैं।
- `reexec(bin_path, arg_li)`: लक्ष्य फ़ाइल के अस्तित्व को सत्यापित करने के बाद नई बाइनरी को इन-प्लेस निष्पादित करता है।

## उपयोग प्रदर्शन

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // वर्तमान प्लेटफ़ॉर्म के ग्रेसफुल रीस्टार्ट कार्यान्वयन प्राप्त करें (Linux में systemd सक्षम, अन्य प्लेटफ़ॉर्म पर चेतावनी के साथ फ़ॉलबैक)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // सिग्नल के अनुसार ग्रेसफुल रीलोड या शटडाउन ड्रेनेज निष्पादित करें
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
