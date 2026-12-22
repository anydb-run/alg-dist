# cron_tick

Rust သက်သက်ဖြင့် အကောင်အထည်ဖော်ထားသော ၅ ကွက်နှင့် ၆ ကွက် ဂရေဂိုရီယန်ပြက္ခဒိန် cron စကားရပ်ခွဲခြမ်းစိတ်ဖြာခြင်းနှင့် နောက်တစ်ကြိမ်အစပျိုးချိန် တွက်ချက်မှု စာကြည့်တိုက်။

တိကျသော ဂရေဂိုရီယန်ပြက္ခဒိန် သင်္ချာနှင့် bitmask ရှာဖွေမှုအပေါ် အခြေခံအကောင်အထည်ဖော်ထားပြီး ပြင်ပအချိန်စာကြည့်တိုက်နှင့် ဒေတာဘေ့စ်အစိတ်အပိုင်းများကို မမှီခိုပါ။ စံ ၅ ကွက် (မိနစ်၊ နာရီ၊ ရက်၊ လ၊ အပတ်)၊ ၆ ကွက် (စက္ကန့်၊ မိနစ်၊ နာရီ၊ ရက်၊ လ၊ အပတ်)၊ မက်ခရိုအမည်များ (`@yearly`၊ `@annually`၊ `@monthly`၊ `@weekly`၊ `@daily`၊ `@midnight`၊ `@hourly`)၊ စာရင်းများ၊ အပိုင်းအခြားများ၊ အဆင့်များနှင့် အပေါင်း/အနုတ် အချိန်ဇုန်အော့ဖ်ဆက်များကို ပံ့ပိုးသည်။

## အသုံးပြုမှုနမူနာ

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // ၅ ကွက် အလုပ်ရက်နေ့ အချိန်သတ်မှတ်စကားရပ်ကို ခွဲခြမ်းစိတ်ဖြာခြင်း (တနင်္လာနေ့မှ သောကြာနေ့ 09:30)။
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (ကြာသပတေးနေ့)။
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // စက္ကန့်ကွက်ပါသော ၆ ကွက်စကားရပ်နှင့် စံမက်ခရိုအမည်များကို ခွဲခြမ်းစိတ်ဖြာခြင်း။
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // နှစ်ထပ်ကာလ ဖေဖော်ဝါရီ ၂၉ ရက် အစီအစဉ်သည် 2024-02-29 မှ ၄ နှစ်ကျော်၍ 2028-02-29 သို့ ခုန်ကူးသည်။
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // တရားမဝင်စကားရပ်နှင့် သတ်မှတ်ချက်ကျော်လွန်သော အချိန်ဇုန်များအတွက် ဖွဲ့စည်းထားသော အမှားကို ပြန်ပေးသည်။
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## အင်တာဖေ့စ်ရှင်းလင်းချက်

- `CronExpr::parse`- ၅ ကွက်၊ ၆ ကွက် သို့မဟုတ် စံမက်ခရိုအမည် cron စကားရပ်ကို ခွဲခြမ်းစိတ်ဖြာသည်။
- `CronExpr::next_fire_sec`- အခြေခံ Unix စက္ကန့်အဆင့် timestamp နှင့် အချိန်ဇုန်အော့ဖ်ဆက် (`[-43200, 50400]` စက္ကန့်) အပေါ် မူတည်၍ အခြေခံအချိန်ထက် အတိအကျကြီးသော နောက်တစ်ကြိမ်အစပျိုးချိန် timestamp ကို တွက်ချက်သည်။
- `Error` နှင့် `Result`- စကားရပ်သဒ္ဒါ သို့မဟုတ် ကွက်သတ်မှတ်ချက်ကျော်လွန်မှုအမှား `InvalidExpr` နှင့် အချိန်ဇုန်အော့ဖ်ဆက်သတ်မှတ်ချက်ကျော်လွန်မှုအမှား `InvalidTz` တို့ကို လွှမ်းခြုံသည်။

## မှီခိုမှုများ

- [thiserror](https://crates.io/crates/thiserror)
