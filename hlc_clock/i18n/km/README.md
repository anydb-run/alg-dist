# hlc_clock

ក្រុមស្លីបនាឡិកាឡូជីកលលាយបញ្ចូលដែលមានលក្ខណៈម៉ូណូតូន រួមមានការផ្ទៀងផ្ទាត់ព្រំដែនខាងលើនៃការរអិលរូបវន្ត។

ផ្តល់សមត្ថភាពបង្កើតស្តាំបស់គ្មានការចាក់សោ និងមានលក្ខណៈម៉ូណូតូនយ៉ាងតឹងរ៉ឹង ព្រមទាំងការរួមបញ្ចូលមូលហេតុឆ្លងកាត់កន្លោង ក្នុងក្នុងកូរតែមួយ។ នៅពេលនាឡិកាជញ្ជាំងរបស់ប្រព័ន្ធអ្នកឈប់ឬត្រឡប់ថយក្រោយ ពឹងផ្អែកលើកាុនទ័រឡូជីកលដើម្បីរក្សាការកើនឡើងតាមលំដាប់ផ្នែក ហើយនៅពេលពេលវេលារូបវន្តខាងឆ្ងាយហួសកម្រិតរអិលដែលបានកំណត់រំពឹងទុក ឬកាុនទ័រឡូជីកលហួសដែន នឹងបដិសេធមិនអាប់ដេតស្ថានភាពក្នុងម្ចាស់។

## ឧទាហរណ៍ប្រើប្រាស់

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // បង្កើតនាឡិកាឡូជីកលលាយបញ្ចូលដែលផ្អែកលើនាឡិកាជញ្ជាំងក្លែងធ្វើ។
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // រួមបញ្ចូលស្តាំបស់ខាងឆ្ងាយដែលស្ថិតក្នុងកម្រិតរអិល ហើយកាុនទ័រឡូជីកលរុញឱ្យលើសពីខាងឆ្ងាយ។
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // បដិសេធស្តាំបស់ខាងឆ្ងាយដែលហួសកម្រិតរអិលអតិបរមា ហើយស្ថានភាពក្នុងម្ចាស់រក្សាដដែល។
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

  // បង្កើតនាឡិកាដែលផ្អែកលើនាឡិកាជញ្ជាំងរបស់ប្រព័ន្ធ ហើយរុញ HlcTs មូលដ្ឋាន។
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## ការពិពណ៌នាអំពីចំណុចប្រទាក់

- `HlcTs`៖ ស្តាំបស់ឡូជីកលលាយបញ្ចូលដែលរៀបចំដោយមីលីវិនាទីរូបវន្ត និងកាុនទ័រឡូជីកល គាំទ្រ `tick` និង `merge`។
- `WallClock`៖ លក្ខណៈប្រភពនាឡិកាជញ្ជាំងមីលីវិនាទីយុគសករាជ Unix ដែលមានបង្កាន់ `SysWallClock` សម្រាប់នាឡិកាជញ្ជាំងរបស់ប្រព័ន្ធ និង `MockWallClock` សម្រាប់តេស្ត។
- `HlcClock`៖ នាឡិកាឡូជីកលលាយបញ្ចូលក្នុងកូរតែមួយដែលមានការផ្ទៀងផ្ទាត់រអិល `max_drift_ms` ផ្តល់នូវ `system`、`new`、`now`、`observe`、`last` និង `max_drift_ms`។
- `DEFAULT_MAX_DRIFT_MS`៖ ចំនួនមីលីវិនាទីអតិបរមាដែលអនុញ្ញាតជាចក្ខីវិជ្ជមានសម្រាប់ការរអិលនាឡិការូបវន្តរវាងកន្លោង។
- `HlcErr` និង `HlcResult`៖ គ្របដណ្តប់លើប្រភេទកំហុសដូចជាការហួសកម្រិតរអិល កាុនទ័រឡូជីកលហួសដែន និងកម្រិតរអិលមិនបញ្ចេញ។

## ភាពអាស្រ័យ

- [thiserror](https://crates.io/crates/thiserror)
