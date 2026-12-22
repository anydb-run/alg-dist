# hlc_clock

ရုပ်ပိုင်းဆိုင်ရာ drift အမြင့်ဆုံးအကန့်အသတ် စစ်ဆေးမှု ပါဝင်သော တစ်သမတ်တည်း hybrid logical clock library။

single-core အတွင်း lock-free နှင့် တင်းကျပ်စွာ တစ်သမတ်တည်း timestamp ဖန်တီးနိုင်စွမ်းနှင့် cross-node causal merge နိုင်စွမ်းကို ပံ့ပိုးသည်။ စနစ် wall clock ရပ်တန့်သွားခြင်း သို့မဟုတ် နောက်ပြန်လှည့်သွားခြင်းဖြစ်သည့်အခါ logical counter အားကိုး၍ partial order တိုးတက်မှုကို ဆက်လက်ထိန်းသိမ်းပြီး၊ remote physical time ကို ကြ

## အသုံးပြုပုံ ဥပမာ

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Mock wall clock ကို အခြေခံသော hybrid logical clock ကို ဖန်တီးသည်။
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // drift threshold အတွင်းရှိ remote timestamp များကို ပေါင်းစည်းပြီး logical counter ကို remote timestamp ထက် ကျော်လွန်အောင် တိုးစေသည်။
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // အမြင့်ဆုံး drift threshold ကို ကျော်လွန်သော remote timestamp များကို ပယ်ချပြီး local state ကို မပြောင်းလဲဘဲ ထားရှိသည်။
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

  // system wall clock ကို အခြေခံသော နာရီကို ဖန်တီးပြီး အောက်ခံ HlcTs ကို တိုးစေသည်။
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## interface ဖော်ပြချက်

- `HlcTs`：ရုပ်ပိုင်းဆိုင်ရာ မီလီစက္ကန့်များနှင့် logical counter ဖြင့် ဖွဲ့စည်းထားသော hybrid logical timestamp ဖြစ်ပြီး `tick` နှင့် `merge` ကို ပံ့ပိုးသည်။
- `WallClock`：Unix epoch မီလီစက္ကန့် wall clock အရင်းအမြစ် trait ဖြစ်ပြီး system wall clock `SysWallClock` နှင့် စမ်းသပ်ရန်အတွက် `MockWallClock` ပါဝင်သည်။
- `HlcClock`：`max_drift_ms` drift စစ်ဆေးမှုပါသော single-core hybrid logical clock ဖြစ်ပြီး `system`၊ `new`၊ `now`၊ `observe`၊ `last` နှင့် `max_drift_ms` ကို ပံ့ပိုးသည်။
- `DEFAULT_MAX_DRIFT_MS`：node များအကြား ရုပ်ပိုင်းဆိုင်ရာ clock drift အတွက် မူလက ခွင့်ပြုထားသော အမြင့်ဆုံး မီလီစက္ကန့်အရေအတွက်ဖြစ်သည်။
- `HlcErr` နှင့် `HlcResult`：drift ကျော်လွန်မှု၊ logical counter overflow နှင့် မမှန်ကန်သော drift threshold စသည့် error အမျိုးအစားများကို လွှမ်းခြုံထားသည်။

## မှီခိုမှုများ

- [thiserror](https://crates.io/crates/thiserror)
