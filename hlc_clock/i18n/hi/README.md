# hlc_clock

भौतिक ड्रिफ्ट की ऊपरी सीमा के सत्यापन वाली मोनोटोनिक हाइब्रिड लॉजिकल क्लॉक लाइब्रेरी।

सिंगल-कोर के भीतर लॉक-रहित, सख्ती से मोनोटोनिक टाइमस्टैम्प उत्पादन और क्रॉस-नोड कॉज़ल मर्ज क्षमता प्रदान करता है। जब सिस्टम वॉल क्लॉक अवरुद्ध या पीछे हट जाए तो लॉजिकल काउंटर के सहारे पार्शियल ऑर्डर में वृद्धि बनाए रखता है, और जब दूरस्थ भौतिक समय पूर्व-निर्धारित ड्रिफ्ट सीमा से आगे निकल जाता है या लॉजिकल काउंटर ओवरफ्लो हो जाता है तो स्थानीय अवस्था को अपडेट करने से इंकार कर देता है।

## उपयोग उदाहरण

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // सिम्युलेटेड वॉल क्लॉक पर आधारित हाइब्रिड लॉजिकल क्लॉक बनाएँ।
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // ड्रिफ्ट सीमा के भीतर दूरस्थ टाइमस्टैम्प को मर्ज करें, लॉजिकल काउंटर को दूरस्थ से आगे बढ़ाएँ।
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // अधिकतम ड्रिफ्ट सीमा से अधिक दूरस्थ टाइमस्टैम्प को अस्वीकार करें, और स्थानीय अवस्था अपरिवर्तित रखें।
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

  // सिस्टम वॉल क्लॉक पर आधारित क्लॉक बनाएँ और अंतर्निहित HlcTs को आगे बढ़ाएँ।
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## इंटरफ़ेस विवरण

- `HlcTs`: भौतिक मिलीसेकंड और लॉजिकल काउंटर से बना हाइब्रिड लॉजिकल टाइमस्टैम्प, जो `tick` और `merge` का समर्थन करता है।
- `WallClock`: Unix एपॉक मिलीसेकंड वॉल क्लॉक स्रोत का ट्रेट, जिसमें इनबिल्ट सिस्टम वॉल क्लॉक `SysWallClock` और परीक्षण हेतु `MockWallClock` शामिल हैं।
- `HlcClock`: `max_drift_ms` ड्रिफ्ट सत्यापन वाली सिंगल-कोर हाइब्रिड लॉजिकल क्लॉक, जो `system`, `new`, `now`, `observe`, `last` और `max_drift_ms` प्रदान करती है।
- `DEFAULT_MAX_DRIFT_MS`: नोड्स के बीच अनुमत अधिकतम भौतिक क्लॉक ड्रिफ्ट का डिफ़ॉल्ट मिलीसेकंड मान।
- `HlcErr` और `HlcResult`: ड्रिफ्ट सीमा पार, लॉजिकल काउंटर ओवरफ्लो और अमान्य ड्रिफ्ट सीमा जैसी त्रुटि प्रकारों को कवर करते हैं।

## निर्भरताएँ

- [thiserror](https://crates.io/crates/thiserror)
