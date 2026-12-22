# hlc_clock

भौतिक ड्रिफ्टची वरिष्ठ मर्यादा तपासणी असलेली मोनोटोनिक मिश्रित लॉजिकल क्लॉक लायब्ररी.

एका कोरमध्ये लॉक-मुक्त, काटेकोरपणे मोनोटोनिक टाइमस्टॅम्प जनरेशन आणि क्रॉस-नोड कॉझल मर्जिंग क्षमता प्रदान करते. सिस्टमचे वॉल क्लॉक स्थिर झाल्यास किंवा मागे गेल्यास, लॉजिकल काउंटरच्या मदतीने पार्शियल ऑर्डरमध्ये वाढ कायम राखते; तसेच दूरवरील नोडचा भौतिक वेळ पूर्वनिर्धारित ड्रिफ्ट थ्रेशोल्ड ओलांडल्यास किंवा लॉजिकल काउंटर ओव्हरफ्लो झाल्यास स्थानिक स्टेटसचे अपडेट नाकारते.

## वापराचे उदाहरण

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // सिम्युलेटेड वॉल क्लॉकवर आधारित मिश्रित लॉजिकल क्लॉक तयार करा.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // ड्रिफ्ट थ्रेशोल्डच्या मर्यादेतील दूरवरील नोडचे टाइमस्टॅम्प मर्ज करा आणि लॉजिकल काउंटर दूरवरील नोडपेक्षा पुढे नेऊन जाऊ द्या.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // कमाल ड्रिफ्ट थ्रेशोल्डपेक्षा अधिक असलेले दूरवरील नोडचे टाइमस्टॅम्प नाकारा आणि स्थानिक स्टेटस अपरिवर्तित ठेवा.
  let too_far = HlcTs::new(2_000, 0);
  if let Err(HlcErr::ClockDriftExceeded {
    remote_ms,
    local_ms,
    max_drift_ms,
  }) = clock.observe(too_far)
  {
    println!(
      "drift rejected: remote={remote_ms}ms local={local_ms}ms limit={max_drift_ms}ms last={:?}",
      clock.last()
    );
  }

  // सिस्टम वॉल क्लॉकवर आधारित क्लॉक तयार करा आणि अंतर्गत HlcTs पुढे नेऊन जा.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## इंटरफेसचे स्पष्टीकरण

- `HlcTs`: भौतिक मिलिसेकंद आणि लॉजिकल काउंटरने बनलेला मिश्रित लॉजिकल टाइमस्टॅम्प; `tick` आणि `merge` सपोर्ट करतो.
- `WallClock`: Unix इरा मिलिसेकंद वॉल क्लॉक स्रोताचे वैशिष्ट्य; यात अंतर्भूत सिस्टम वॉल क्लॉक `SysWallClock` आणि चाचणीसाठी `MockWallClock` समाविष्ट आहेत.
- `HlcClock`: `max_drift_ms` ड्रिफ्ट तपासणीसह एका कोरसाठी मिश्रित लॉजिकल क्लॉक; `system`, `new`, `now`, `observe`, `last` आणि `max_drift_ms` प्रदान करते.
- `DEFAULT_MAX_DRIFT_MS`: नोड्समधील भौतिक क्लॉक ड्रिफ्टसाठी परवानगी दिलेली डिफॉल्ट कमाल मिलिसेकंद मूल्य.
- `HlcErr` आणि `HlcResult`: ड्रिफ्ट थ्रेशोल्ड ओलांडणे, लॉजिकल काउंटर ओव्हरफ्लो होणे आणि अवैध ड्रिफ्ट थ्रेशोल्ड यांसारख्या त्रुटींचे प्रकार समाविष्ट करतात.

## अवलंबित्वे

- [thiserror](https://crates.io/crates/thiserror)
