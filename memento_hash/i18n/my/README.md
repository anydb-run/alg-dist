# memento_hash

MementoHash ကိုက်ညီမှုဟက်ရှ်နှင့် နိုဒ်ရိုက်တင်းစက်ဝိုင်း — အနည်းဆုံးဒေတာပြောင်းရွှေ့မှုနှင့် နောက်ဆုံးဝင်-ပထမထွက် စလော့ပြန်လည်ထူထောင်မှုကို ပံ့ပိုးပါသည်။

JumpHash ကို အခြေခံ၍ ပေါ့ပါးသော အစားထိုးမှုမှတ်တမ်းဇယားတစ်ခုကို တိုးချဲ့ထားပြီး နိုဒ်မည်သည့်အရာကို ဝင်ရောက်/အပြင်ထွက်သည်ဖြစ်စေ ထိခိုက်ခံရသည့် စလော့များ၏ ဒေတာကိုသာ ပြောင်းရွှေ့ရန်လိုအပ်ကာ ဗာခ်ထော့နိုဒ်စက်ဝိုင်းနှင့် မှတ်ဉာဏ်အများအပြားသုံးစွဲမှု မလိုအပ်ပါ။ ဖော်ပြချက်အမျိုးအစားသည် `icode` ဘိုင်နာရီ ကုဒ်ဖွင့်/ပိတ်မှုကို မူလအတိုင်းပံ့ပိုးပြီး `serde` ကို မမှီခိုပါ။

## အသုံးပြုပုံနမူနာ

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // JumpHash ကို တိုက်ရိုက်အသုံးပြု၍ ဘတ် 64 ခုအဖြစ် မြေပုံချပါ။
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash သည် ဘတ်မည်သည့်အရာကိုမဆို ဖယ်ရှားခြင်းနှင့် နောက်ဆုံးဝင်-ပထမထွက် ပြန်လည်ထူထောင်ခြင်းတို့ကို ပံ့ပိုးပါသည်။
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing သည် ကီးနှင့် ရှာ့ဒ်များကို မည်သည့် NodeId တစ်ခုသို့မဆို မြေပုံချပေးပါသည်။
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId နှင့် ShardId တို့သည် icode ဖြင့် ကုဒ်ဖွင့်/ပိတ်ပြီး serde ကို မမှီခိုပါ။
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## အင်တာဖေ့စ်ရှင်းလင်းချက်

- `hash64`：ပလက်ဖောင်းအမျိုးမျိုးတွင် သေချာတည်ငြိမ်သော ဆီးဒ်ပါ 64-ဘစ် ဟက်ရှ်ဖန်ရှင်။
- `jump_hash` နှင့် `bucket_in`：အခြေအနေမှတ်တမ်းမရှိသော JumpHash ဘတ်ခွဲဖန်ရှင်များ။
- `MementoHash`：မည်သည့်စလော့ကိုမဆို ထည့်သွင်း/ဖယ်ရှားနိုင်ပြီး တစ်သမတ်တည်းရှိမှုနှင့် အနည်းဆုံးဒေတာပြောင်းရွှေ့မှုကို ထိန်းသိမ်းပေးသော ဟက်ရှ်အင်ဂျင်။
- `NodeRing`：မည်သည့် `NodeId` နှင့် `ShardId` အတွက်မဆို အသုံးပြုနိုင်သော ဖြန့်ဝေရိုက်တင်းစက်ဝိုင်း။
- `NodeId` နှင့် `ShardId`：`icode::Encode` နှင့် `icode::Decode` ကို အကောင်အထည်ဖော်ထားသော နိုဒ်နှင့် ရှာ့ဒ်ဖော်ပြချက်အမျိုးအစားများ။
- `Error` နှင့် `Result`：စက်ဝိုင်းချွန်ထားခြင်း၊ မသင့်လျော်သော ဘတ်အရေအတွက်၊ နိုဒ်ထပ်ကန်ခြင်းနှင့် အညွှန်းကိန်းဖောက်ထွက်ခြင်း စသည့် အမှားအခြေအနေများကို ဖုံးကွယ်ထားပါသည်။

## မှီခိုအားထားသည့်အရာများ

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
