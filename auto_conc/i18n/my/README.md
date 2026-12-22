# auto_conc

မျာပြားသော interface များ၊ မျာပြားသော token များအတွက် concurrent calls ကိုလုပ်ဆောင်သော adaptive concurrent scheduler ဖြစ်ပြီး [hio](https://docs.rs/hio) single-core async runtime ပေါ်မှာ လည်ပတ်တော့သည်။

upstream service ၏ အမှန်တကယ် rate limit threshold များသည် အချိန်နှင့် key quota အလိုက် ပြောင်းလဲလေ့ရှိသောကြောင့် ပုံသေ concurrency အရေအတွက်သည် throughput ကို ဖြုန်းတီးစေခြင်း သို့မဟုတ် rate limit ကို ထပ်ခါတလဲလဲ ဖြစ်ပေါ်စေခြင်း ရှိနိုင်သည်။

`auto_conc` သည် slot တစ်ခုစီအတွက် concurrency အများဆုံးကို `1` မှ စတင် probe လုပ်ပြီး first-byte latency လမ်းကြောင်းနှင့် response ရလဒ်များအရ window ကို ချောမွေ့စွာ ချိန်ညှိသည်။ ထို့အပြင် rate limit ဖြစ်ခြင်း သို့မဟုတ် အပြီးအပိုင် ပျက်ပြားခြင်းတွင် slot ကို ပြောင်းလဲအသုံးပြုပြီး သီးခြားခွဲထုတ်သည်။

## အသုံးပြုခြင်း

Linux သည် မူလကတည်းက `hio/uring` ကို အသုံးပြုထားသည်။ အက်ပ်လီကေးရှင်းက `hio/epoll` ကိုလည်း တစ်ပြိုင်နက် အသုံးပြုပြီးနောက် ကာနယ် သို့မဟုတ် ကွန်တိန်နာက `io_uring` ကို ပိတ်ထားပါက အလုပ်လုပ်နေစဉ်တွင် `epoll` သို့ အလိုအလျောက် ပြန်လည်သုံးစွဲမည်။ `epoll` ကိုသာ အသုံးပြုသည့်အခါ အက်ပ်လီကေးရှင်းသည် ဤလိုင်ဘရာရီနှင့် `hio` တို့၏ မူလသတ်မှတ်ချက်များကို ပိတ်ပြီး `hio/epoll` ကို အသုံးပြုရမည်။

```rust
//! အလိုအလျောက်ချိန်ညှိနိုင်သော တစ်ခုတည်းသော slot စီစဉ်ခြင်း သရုပ်ပြ： လုပ်ငန်းခွင့်ရယူခြင်း၊ ပထမဆုံး byte ကြာချိန်ကို အစီရင်ခံခြင်း၊ rate limit အအေးခံခြင်းကို ကိုင်တွယ်ခြင်းနှင့် snapshot ဖတ်ခြင်း
//!
//! cargo run -p auto_conc --example sim

use std::{num::NonZeroU16, time::Duration};

use auto_conc::{Acquire, Cfg, Hub, Outcome, Prio, SlotSet};

#[hio::main]
async fn main() {
  let hub = Hub::with_cfg(
    2,
    Cfg {
      max_conc: NonZeroU16::new(64).unwrap(),
      ..Cfg::default()
    },
  );
  let mut avoid = SlotSet::new(2);

  // New ဦးစားပေးဖြင့် ပထမဆုံးအသုံးပြုနိုင်သော slot ကို တောင်းဆိုသည်
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // ပထမဆုံး valid response data ရရှိလိုက်ချင်း TTFB ကို အချိန်မီ တင်ပြပါမည်
    lease.on_first_byte(Duration::from_millis(120));
    // ထို slot သည် 429 rate limit ဖြစ်ပေါ်ပြီး cooldown အကြံပြုကြာချိန်ကို ရယူခြင်းကို ပုံဖော်သည်
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // ထပ်ကြိုးစားချိန်တွင် cooldown ဖြစ်နေသော slot ကို ကျော်ပြီး ကျန်းမာသော အခြား slot သို့ ချက်ချင်း စီစဉ်သည်
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::Retry, &avoid).await {
    let slot = lease.slot();
    lease.on_first_byte(Duration::from_millis(90));
    lease.settle(Outcome::Ok { tok: 420 });
    println!("retry succeeded on slot {slot}");
  }

  let snap = hub.snap();
  println!("peak={} cap={} tok={}", snap.peak, snap.cap, snap.tok);
}
```

ဥပမာ run လုပ်ခြင်း:

```bash
cargo run -p auto_conc --example sim
```

## အင်တာဖေ့စ်

### Hub

slot များစွာအတွက် အလိုအလျောက်ချိန်ညှိနိုင်သော concurrency စီစဉ်ရာ ဗဟို။

- `Hub::new(slot_cnt, max_conc)`：default parameter များ၊ သတ်မှတ် slot အရေအတွက်နှင့် global concurrency အများဆုံးဖြင့် scheduler ကို ဖန်တီးသည်
- `Hub::with_cfg(slot_cnt, cfg)`：စိတ်ကြိုက် `Cfg` ဖြင့် scheduler ကို ဖန်တီးသည်
- `acquire(prio, avoid)`：priority အလိုက် အသုံးပြုနိုင်သော slot lease ကို တောင်းဆိုပြီး `avoid` ထဲရှိ slot များကို ကျော်ကာ `Acquire` ကို ပြန်ပေးသည်
- `snap()`：global အနှစ်ချုပ် snapshot `HubSnap`（လက်ရှိ concurrency၊ စဝင်ပြီးသော stream အရေအတွက်၊ လက်ရှိ window နှင့် `cap`၊ သမိုင်းအမြင့်ဆုံး၊ queue အရေအတွက်၊ အသက်ရှင်နေသော slot အရေအတွက်၊ စုစည်းထားသော token အရေအတွက်）ကို ပြန်ပေးသည်
- `slot_snap(slot)`：သတ်မှတ် slot ၏ `SlotSnap` snapshot ကို ပြန်ပေးသည်

### Cfg နှင့် DEFAULT_MAX

scheduler parameter ပြင်ဆင်သတ်မှတ်ချက်:

- `DEFAULT_MAX`：default global concurrency အများဆုံး `4096`（slot တစ်ခုတည်းအတွက် `1` မှ စတင် probe လုပ်ဆဲ）
- `max_conc`：global concurrency စုစုပေါင်း အများဆုံး
- `probe_step`။ data အတည်ပြုပြီး ကျန်းမာသော အခြေအနေတွင် window ချဲ့ချိန်ကွာအိုပ်အတန်ငယ်ဆုံး (default `1s`၊ `0` အဖြစ် သတ်မှတ်ပါက ပထမ byte ရောက်မှုနှုန်းအပေါ် မူတည်၍သာ window ချဲ့ရမည်)
- `base_cool` / `max_cool`：rate limit cooldown အခြေခံနှင့် အများဆုံးကြာချိန်（default `1s` မှ `30s`）
- `pace_gap`：slot တစ်ခုတည်းမှ ဆက်တိုက် packet ပို့သည့် အနည်းဆုံးအကွာအဝေး（default `25ms`）

### Acquire နှင့် Lease

- `Acquire::Lease(lease)`။ ရယူထားသော slot lease။ `slot()` သည် slot index ကို ပြန်ကိုင်သည်၊ `on_first_byte(ttft)` သည် ပထမ response data ရရှိလိုက်ချင်း latency baseline ကို refresh လုပ်ပြီး fast-startup window expansion ကို ဖွင့်ပေးသည်၊ `settle(outcome)` သည် ဤ request ကို အပြီးသတ်ပြီး cooldown ညွှန်ကြားချက် ပြန်ကိုင်သည်
- `Acquire::Exhausted`：အသက်ရှင်နေသော slot များ ကျန်ရှိသေးသော်လည်း အားလုံးကို `avoid` က ဖုံးလွှမ်းထားသည်
- `Acquire::AllDead`：slot အားလုံး အပြီးအပိုင် ပိတ်ထားပြီး（သို့မဟုတ် slot အရေအတွက်သည် `0`）

`Lease` ကို `settle` မခေါ်မီ လွှင့်ပစ်ပါက `Outcome::Abort` အတိုင်း အလိုအလျောက် quota ပြန်အပ်သည်။

### Outcome

request settle တုံ့ပြန်ချက်:

- `Outcome::Ok { tok }`：request အောင်မြင်ပြီး token အရေအတွက်ကို စုစည်းသည်
- `Outcome::Congest { severity, retry_after, tok }`：rate limit၊ overload သို့မဟုတ် network ယိမ်းယိုင်မှုဖြစ်ပြီး window လျှော့ချခြင်းနှင့် cooldown ကို ဖြစ်ပေါ်စေသည်
- `Outcome::Abort`：local cancel သို့မဟုတ် congestion မဟုတ်သော မအောင်မြင်မှုဖြစ်ပြီး slot ကို ပြန်အပ်ရုံသာဖြစ်ကာ window ကို မလျှော့ချပါ
- `Outcome::Dead { code }`：authentication သို့မဟုတ် quota အပြီးအပိုင် ပျက်ပြားခြင်း（ဥပမာ HTTP 401–403）ဖြစ်ပြီး ထို slot ကို အပြီးအပိုင် သီးခြားခွဲထုတ်သည်

### Prio၊ Phase နှင့် SlotSet

- `Prio`：request queue ၏ တင်းကြပ်သော သုံးအဆင့် priority ဖြစ်ပြီး အစဉ်အတိုင်း `Retry`（ထပ်ကြိုးစားခြင်း）、`Cont`（အဆက်မပြတ် အကြိမ်များစွာ ဆက်လုပ်ခြင်း）နှင့် `New`（အလုပ်အသစ်）ဖြစ်သည်
- `Phase`-သည် slot များ ပိတ်ဆို့မှုအဆင့်ဖြစ်ပြီး `Idle`၊ `Fast`（အမြန်စတင်）၊ `Probe`၊ `Cruise`၊ `Cool`၊ `Recover` နှင့် `Dead` တို့ ပါဝင်သည်
- `SlotSet`：request တစ်ခုအတွင်း စမ်းသပ်ပြီးသော slot များကို မှတ်တမ်းတင်သည့် compact bitmap ဖြစ်ပြီး `<= 64` slot အားလုံးကို inline အနေဖြင့် heap allocation မလိုဘဲ သိမ်းဆည်းသည်

## ယန္တရား

- Data-driven fast-startup။ တစ်ခုစီသော slot သည် `Idle` မှ ပထမ request ထုတ်ပို့ပြီးနောက် `Fast` stage သို့ ဝင်ရောက်ပြီး `1` မှ စတင်သည်၊ တစ်ချိန်တည်းတွင် အများဆုံး `1` ကျပ်သာ valid data မရရှိသေးသော in-flight request ကို ထိန်းထားသည်။ ပထမ response data ရရှိပြီး နောက်ဆုံး window ချဲ့ပြီးနောက်မှ `probe_step` (default `1` စက္ကန့်၊ `0` အဖြစ် သတ်မှတ်နိုင်သည်) အနည်းဆုံး ကျော်လွန်မှသာ `1` ချဲ့ပြီး နောက် concurrency ကို ဖြတ်ပေးသည်၊ ပထမဆုံး congestion သို့မဟုတ် error ပေါ်တက်သည်အထိ
- In-stream anchored backoff။ `Fast` stage တွင် ချက်ချင်းအမှား တစ်ခုခု သို့မဟုတ် နောက်ပိုင်း congestion များပေါ်တက်ပါက fast-startup ကို ချက်ချင်း ရပ်တံ့ပြီး backoff လုပ်သည်။ တစ် generation တစ်ခုအတွင်း concurrency error များဖြစ်ပါက window ကို တစ်ကြိမ်သာ ချဉ်းကပ်သည်၊ lower bound ကို ပထမ response data ရရှိပြီးသော in-stream request အရေအတွက်တွင် anchor လုပ်ထားပြီး serial cascading window shrinking ကို ကာကွယ်သည်
- Single-probe recovery။ Cooldown ပြီးနောက် `Recover` stage သို့ ဝင်ရောက်ပြီး `1` ကျပ်သာ unconfirmed request ကို ဖြတ်ပေး၍ upstream recovery ကို စမ်းသပ်သည်၊ ပထမ response data ရရှိပြီးနောက်မှ `Cruise` သို့ ပြောင်း၍ window အားလုံးကို ဖွင့်ပေးသည်
- သုံးအဆင့် O(1) queue နှင့် single timer：slot slab နှင့် single timer waker ကို အသုံးပြုပြီး task cancel သို့မဟုတ် timeout ဖြင့် Future ကို လွှင့်ပစ်ချိန်တွင် O(1) ဖြင့် ဖယ်ရှားနိုင်ကာ background leak မရှိပါ
