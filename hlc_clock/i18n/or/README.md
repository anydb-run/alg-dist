# hlc_clock

ଭୌତିକ ଡ୍ରିଫ୍ଟର ଉପର ସୀମା ଯାଞ୍ଚ ସମ୍ପନ୍ନ ଏକ ଏକଘାତୀ ମିଶ୍ରିତ ଲଜିକାଲ୍ ଘଣ୍ଟା ଲାଇବ୍ରେରି।

ଏକକ କୋର୍‌ରେ ଲକ୍-ରହିତ, କଠୋର ଏକଘାତୀ ଟାଇମ୍‌ଷ୍ଟାମ୍ପ ଜେନେରେସନ୍ ଏବଂ କ୍ରସ୍-ନୋଡ୍ କାରଣାତ୍ମକ ମର୍ଜ କ୍ଷମତା ପ୍ରଦାନ କରେ। ସିଷ୍ଟମ୍ ୱାଲ୍‌କ୍ଲକ୍ ଅଟକିଯିବା କିମ୍ବା ପଛକୁ ଯିବା ସମୟରେ ଲଜିକାଲ୍ କାଉଣ୍ଟର୍‌ର ସାହାଯ୍ୟରେ ଆଂଶିକ କ୍ରମ ବୃଦ୍ଧି ବଜାୟ ରଖେ, ଏବଂ ଦୂରସ୍ଥ ଭୌତିକ ସମୟ ପୂର୍ବନିର୍ଦ୍ଧାରିତ ଡ୍ରିଫ୍ଟ ସୀମା ଅତିକ୍ରମ କଲେ କିମ୍ବା ଲଜିକାଲ୍ କାଉଣ୍ଟର୍ ଓଭରଫ୍ଲୋ ହେଲେ ସ୍ଥାନୀୟ ଷ୍ଟେଟ୍ ଅପଡେଟ୍ କରିବାକୁ ପ୍ରତ୍ୟାଖ୍ୟାନ କରେ।

## ବ୍ୟବହାର ଉଦାହରଣ

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // ସିମୁଲେଟେଡ୍ ୱାଲ୍‌କ୍ଲକ୍ ଆଧାରିତ ମିଶ୍ରିତ ଲଜିକାଲ୍ ଘଣ୍ଟା ସୃଷ୍ଟି କରନ୍ତୁ।
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // ଡ୍ରିଫ୍ଟ ସୀମା ମଧ୍ୟରେ ଥିବା ଦୂରସ୍ଥ ଟାଇମ୍‌ଷ୍ଟାମ୍ପକୁ ମର୍ଜ କରନ୍ତୁ, ଲଜିକାଲ୍ କାଉଣ୍ଟର୍ ଦୂରସ୍ଥ ସମୟକୁ ଅତିକ୍ରମ କରି ଆଗକୁ ବଢ଼େ।
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // ସର୍ବାଧିକ ଡ୍ରିଫ୍ଟ ସୀମା ଅତିକ୍ରମ କରୁଥିବା ଦୂରସ୍ଥ ଟାଇମ୍‌ଷ୍ଟାମ୍ପକୁ ପ୍ରତ୍ୟାଖ୍ୟାନ କରନ୍ତୁ, ଏବଂ ସ୍ଥାନୀୟ ଷ୍ଟେଟ୍ ଅପରିବର୍ତ୍ତିତ ରହେ।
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

  // ସିଷ୍ଟମ୍ ୱାଲ୍‌କ୍ଲକ୍ ଆଧାରିତ ଘଣ୍ଟା ସୃଷ୍ଟି କରନ୍ତୁ ଏବଂ ଅଧସ୍ଥ ହୋଇଥିବା HlcTs କୁ ଆଗକୁ ବଢ଼ାନ୍ତୁ।
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## ଇଣ୍ଟରଫେସ୍ ବିବରଣୀ

- `HlcTs`: ଭୌତିକ ମିଲିସେକେଣ୍ଡ ଏବଂ ଲଜିକାଲ୍ କାଉଣ୍ଟର୍‌ରୁ ଗଠିତ ମିଶ୍ରିତ ଲଜିକାଲ୍ ଟାଇମ୍‌ଷ୍ଟାମ୍ପ, ଯାହା `tick` ଏବଂ `merge` କୁ ସମର୍ଥନ କରେ।
- `WallClock`: Unix ଯୁଗାର ମିଲିସେକେଣ୍ଡ ୱାଲ୍‌କ୍ଲକ୍ ଉତ୍ସ ଲକ୍ଷଣ, ଏଥିରେ ଅନ୍ତର୍ନିହିତ ସିଷ୍ଟମ୍ ୱାଲ୍‌କ୍ଲକ୍ `SysWallClock` ଏବଂ ପରୀକ୍ଷା ପାଇଁ `MockWallClock` ରହିଛି।
- `HlcClock`: `max_drift_ms` ଡ୍ରିଫ୍ଟ ଯାଞ୍ଚ ସହିତ ଏକକ କୋର୍ ମିଶ୍ରିତ ଲଜିକାଲ୍ ଘଣ୍ଟା, ଯାହା `system`, `new`, `now`, `observe`, `last` ଏବଂ `max_drift_ms` ପ୍ରଦାନ କରେ।
- `DEFAULT_MAX_DRIFT_MS`: ନୋଡ୍‌ଗୁଡ଼ିକ ମଧ୍ୟରେ ଅନୁମୋଦିତ ସର୍ବାଧିକ ଭୌତିକ ଘଣ୍ଟା ଡ୍ରିଫ୍ଟର ମିଲିସେକେଣ୍ଡ ସଂଖ୍ୟା।
- `HlcErr` ଏବଂ `HlcResult`: ଡ୍ରିଫ୍ଟ ସୀମା ଅତିକ୍ରମ, ଲଜିକାଲ୍ କାଉଣ୍ଟର୍ ଓଭରଫ୍ଲୋ ଏବଂ ଅବୈଧ ଡ୍ରିଫ୍ଟ ସୀମା ଭଳି ତ୍ରୁଟି ପ୍ରକାରଗୁଡ଼ିକୁ ଅନ୍ତର୍ଭୁକ୍ତ କରେ।

## ନିର୍ଭରତା

- [thiserror](https://crates.io/crates/thiserror)
