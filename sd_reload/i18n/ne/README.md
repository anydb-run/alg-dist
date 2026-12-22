# sd_reload

पूर्णतः Rust मा कार्यान्वयन गरिएको systemd सूचना, सकेट सक्रियण, सङ्केत कब्जा, सुव्यवस्थित खालीकरण र स्थानीय हट रिप्लेसमेन्ट लाइब्रेरी।

`libsystemd` C निर्भरता शून्य, `Type=notify` र `ExecReload=kill -HUP $MAINPID` सञ्चालन मोडसँग अनुकूलित; यसले `/opt/bin` मा बाइनरी परमाणु रूपमा प्रतिस्थापन गरेपछि `$MAINPID` नगुमाई सञ्चारणाधीन अनुरोधहरू सुरक्षित रूपमा खाली गरी स्थानीय रूपमा नयाँ इमेजमा स्विच गर्न सक्षम बनाउँछ।

## विशेषताहरू

- क्रस-प्लेटफर्म एब्स्ट्र्याक्सन विशेषता: `GracefulReload` ले सङ्केत, अवस्था सूचना, लिसनिङ डिस्क्रिप्टर र स्थानीय हट रिप्लेसमेन्ट एकीकृत रूपमा समेट्छ; Linux मा `LinuxReload` प्रयोग गरिन्छ, अन्य प्लेटफर्महरूमा डिफल्ट `WarnReload` ले चेतावनी प्रदर्शन गरी छोड्छ, पछि आवश्यकताअनुसार नयाँ कार्यान्वयन जोड्न सकिन्छ।
- पूर्णतः Rust `sd_notify`: सामान्य पाथ र Linux एब्स्ट्र्याक्ट सकेट (`@` उपसर्ग) दुवै समर्थन गर्छ; `NOTIFY_SOCKET` सेट नभए शान्त रूपमा `Ok(false)` फर्काउँछ।
- पूर्ण अवस्था सूचना: `notify_ready`, `notify_reloading` (`MONOTONIC_USEC` सहित), `notify_stopping`, `notify_status` र `notify_watchdog` उपलब्ध गराउँछ।
- सकेट सक्रियण विश्लेषण: `LISTEN_PID` जाँच गरी `LISTEN_FDS` तथा `LISTEN_FDNAMES` विश्लेषण गर्छ।
- असमकालिक सङ्केत-सुरक्षित कब्जा: `SIGHUP` (पुनःलोड) र `SIGTERM`/`SIGINT` (बन्द) कब्जा गर्छ; बन्द हुने प्राथमिकता पुनःलोडभन्दा उच्च हुन्छ।
- सुव्यवस्थित खालीकरण गेट: `DrainGate` ले खालीकरणपछिका नयाँ कार्यहरू अस्वीकार गर्छ, सबै `DrainGuard` रिलिज हुने वा टाइमआउट फर्कने प्रतीक्षा गर्छ; `reload_with_drain` र `shutdown_with_drain` समन्वय विधि उपलब्ध गराउँछ।
- स्थानीय हट रिप्लेसमेन्ट: `reexec` ले Unix मा `execve` मार्फत स्थानीय रूपमा नयाँ बाइनरी लोड गर्दै प्रोसेस PID कायम राख्छ; असफल भए स्वतः गेट पुनःस्थापन गरी तयारी सूचना दिन्छ।

## इन्टरफेसहरू

- `GracefulReload`, `LinuxReload` (केवल Linux), `WarnReload`, `PlatformReload`, `platform()`: क्रस-प्लेटफर्म सुव्यवस्थित पुनःसुरु विशेषता र डिफल्ट इन्स्ट्यान्स।
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: systemd सूचना सन्देश पठाउँछ।
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: विरासतमा प्राप्त लिसनिङ डिस्क्रिप्टर विश्लेषण गर्छ।
- `install()`, `poll()`, `take()`, `clear()`: `Signal::Reload` / `Signal::Shutdown` दर्ता र उपभोग गर्छ।
- `DrainGate`, `DrainGuard`: नयाँ कार्य प्रवेश र खालीकरण प्रतीक्षा नियन्त्रण गर्छ।
- `reexec(bin_path, arg_li)`: लक्ष्य फाइल उपस्थित छ भनी जाँच गरेपछि स्थानीय रूपमा नयाँ बाइनरी चलाउँछ।

## प्रयोग प्रदर्शन

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // वर्तमान प्लेटफर्मको सुव्यवस्थित पुनःसुरु कार्यान्वयन प्राप्त गर्नुहोस् (Linux मा systemd सक्रिय, अन्य प्लेटफर्महरूमा चेतावनीसहित पछि हट्ने)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // सङ्केतअनुसार सुव्यवस्थित पुनःलोड वा बन्द खालीकरण निष्पादन गर्नुहोस्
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
