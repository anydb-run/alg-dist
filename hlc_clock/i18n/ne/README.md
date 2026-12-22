# hlc_clock

भौतिक ड्रिफ्टको माथिल्लो सीमा जाँचसहितको मोनोटोनिक मिश्रित लजिकल क्लक लाइब्रेरी।

एकल कोरभित्र लकबिना, कडाइका साथ मोनोटोनिक टाइमस्ट्याम्ब उत्पादन र नोडहरूबीच कारणात्मक मर्ज गर्ने क्षमता प्रदान गर्छ। सिस्टमको वाल क्लक रोकिने वा पछाडि फर्किने अवस्थामा लजिकल काउन्टरको सहाराले आंशिक क्रम बढिरहन्छ, र टाढाको भौतिक समय निर्धारित ड्रिफ्ट सीमा नाघे वा लजिकल काउन्टर ओभरफ्लो भए स्थानीय अवस्था अपडेट गर्न अस्वीकार गर्छ।

## प्रयोग उदाहरण

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // अनुकरण गरिएको वाल क्लकमा आधारित मिश्रित लजिकल क्लक सिर्जना गर्नुहोस्।
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // ड्रिफ्ट सीमाभित्रका टाढाका टाइमस्ट्याम्बहरू मर्ज गर्नुहोस् र लजिकल काउन्टरलाई टाढाको समयभन्दा अघि बढाउनुहोस्।
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // अधिकतम ड्रिफ्ट सीमा नाघेका टाढाका टाइमस्ट्याम्बहरू अस्वीकार गर्नुहोस् र स्थानीय अवस्था अपरिवर्तित राख्नुहोस्।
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

  // सिस्टमको वाल क्लकमा आधारित क्लक सिर्जना गरी अन्तर्निहित HlcTs लाई अघि बढाउनुहोस्।
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## इन्टरफेस विवरण

- `HlcTs`: भौतिक मिलिसेकेन्ड र लजिकल काउन्टरले बनेको मिश्रित लजिकल टाइमस्ट्याम्ब, जसले `tick` र `merge` समर्थन गर्छ।
- `WallClock`: Unix इपोकका मिलिसेकेन्डमा आधारित वाल क्लक स्रोतको विशेषता; यसमा सिस्टमको वाल क्लक `SysWallClock` र परीक्षणका लागि `MockWallClock` समावेश छन्।
- `HlcClock`: `max_drift_ms` ड्रिफ्ट जाँचसहितको एकल-कोर मिश्रित लजिकल क्लक, जसले `system`, `new`, `now`, `observe`, `last` र `max_drift_ms` प्रदान गर्छ।
- `DEFAULT_MAX_DRIFT_MS`: नोडहरूबीच अनुमति दिइने भौतिक क्लक ड्रिफ्टको डिफल्ट अधिकतम मिलिसेकेन्ड।
- `HlcErr` र `HlcResult`: ड्रिफ्ट सीमा नाघिने, लजिकल काउन्टर ओभरफ्लो हुने र अवैध ड्रिफ्ट सीमाजस्ता त्रुटि प्रकारहरू समेट्छन्।

## निर्भरताहरू

- [thiserror](https://crates.io/crates/thiserror)
