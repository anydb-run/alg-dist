# quepaxa_io

IO driver မပါသော QuePaxa သက်သေခံအဖွဲ့၏ တစ်ကြိမ်သာဆောင်ရွက်သည့် သဘောတူညီမှုအင်ဂျင်။

ဖြစ်ရပ်အသွင်းများနှင့် လုပ်ဆောင်ချက်အထွက်များမှတစ်ဆင့် ကွန်ရက်နှင့် သိုလှောင်မှုအလွှာများကို ခွဲထုတ်ထားပြီး၊ ကြိုတင်ရွေးချယ်ထားသော အဓိကနိုဒ်သည် ပဋိပက္ခမရှိသည့်အခါ တစ်ကြိမ်တည်းဖြင့် slot များကို တင်သွင်းနိုင်သည်။ နိုဒ်များအပြိုင်အဆိုင်ဖြစ်ခြင်း သို့မဟုတ် partition ပြန်လည်ပေါင်းစည်းခြင်းများဖြစ်ပေါ်သည့်အခါ ကျပန်းအလေးအနှက်အရ အကြိမ်ကြိမ်သို့ အလိုအလျောက်ပြန်ဆုတ်ကာ၊ heartbeat လိုက်လံမှုနှင့် snapshot compression တပ်ဆင်မှုတို့ကိုလည်း ပံ့ပိုးပေးသည်။

## အသုံးပြုပုံနမူနာ

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // သက်သေခံအဖွဲ့ရှိ နိုဒ်တစ်ခုစီအတွက် replica state machine ကို စတင်တည်ဆောက်ပါ။
  for &id in &member_li {
    let cfg = ConsensusCfg {
      self_id: id,
      member_li: member_li.clone(),
      retransmit_tick: 2,
      heartbeat_tick: 4,
      max_payload_byte: 4096,
    };
    replica_map.insert(id, Replica::new(cfg)?);
  }

  let leader = NodeId(1);
  let mut queue: VecDeque<Envelope> = VecDeque::new();
  let mut commit_li: Vec<(NodeId, Slot, Vec<u8>)> = Vec::new();

  // ကြိုတင်ရွေးချယ်ထားသော အဓိကနိုဒ်သည် တစ်ကြိမ်သာဆောင်ရွက်သည့် လမ်းကြောင်းမြန်မှတစ်ဆင့် အမိန့်နှစ်ခုကို ဆက်တိုက်တင်သွင်းပါ။
  for cmd in [b"set:alpha=1".as_slice(), b"set:beta=2".as_slice()] {
    if let Some(rep) = replica_map.get_mut(&leader) {
      for act in rep.step(Input::Propose {
        payload: cmd.to_vec(),
      })? {
        match act {
          Action::Send(env) => queue.push_back(env),
          Action::Commit { slot, payload, .. } => commit_li.push((leader, slot, payload)),
          Action::NeedSnapshot { .. } => {}
        }
      }
    }

    while let Some(env) = queue.pop_front() {
      let target = env.to;
      if let Some(rep) = replica_map.get_mut(&target) {
        for act in rep.step(Input::Msg(env))? {
          match act {
            Action::Send(next) => queue.push_back(next),
            Action::Commit { slot, payload, .. } => commit_li.push((target, slot, payload)),
            Action::NeedSnapshot { .. } => {}
          }
        }
      }
    }
  }

  // တင်သွင်းပြီးသား slot များ၏ compressed snapshot ကို ဖန်တီးပြီး ရှေးဟောင်း log များကို ဖယ်ရှားပါ။
  if let Some(rep) = replica_map.get_mut(&leader) {
    let snap = rep.compact_through(Slot(1), b"state-v2".to_vec())?;
    println!(
      "leader fast_path={} committed={:?} snap_through={:?} total_commit={}",
      rep.fast_path_count(),
      rep.committed_slot(),
      snap.through_slot,
      commit_li.len()
    );
  }

  Ok(())
}
```

## အင်တာဖေ့စ်ရှင်းလင်းချက်

- `Replica`：IO driver မပါသော သက်သေခံအဖွဲ့ replica state machine ဖြစ်ပြီး၊ `step` မှတစ်ဆင့် `Input` ကို ကိုင်တွယ်ကာ `Action` စာရင်းကို ပြန်လည်ပေးပို့သည်။ `compact_through` မှတစ်ဆင့် တင်သွင်းပြီးသား slot များကို ဖြတ်တောက်နိုင်သည်။
- `ConsensusCfg` နှင့် `Snapshot`：သက်သေခံအဖွဲ့၏ configuration parameter များနှင့် နောက်ကျနေသော နိုဒ်များ လိုက်လံရယူရန်အတွက် အသုံးပြုသည့် snapshot description structure များ။
- `Input` နှင့် `Action`：ပြင်ပအသွင်းဖြစ်ရပ်များ (ကွန်ရက် envelope၊ logical clock tick၊ local proposal၊ snapshot တပ်ဆင်မှု) နှင့် အကောင်အထည်ဖော်ရမည့် side effect များ (ပက်ကက်ပို့ခြင်း၊ အစဉ်လိုက်တင်သွင်းခြင်း၊ snapshot တောင်းဆိုခြင်း)။
- `Envelope` နှင့် `Msg`：နိုဒ်များအကြား လဲလှယ်သည့် request မှတ်တမ်း၊ response မှတ်တမ်း၊ ဆုံးဖြတ်ချက်အသိပေးမှု၊ လိုက်လံမှုနှင့် heartbeat မက်ဆေ့ချ်များ။
- `SlotProposer`၊ `Register` နှင့် `Summary`：တစ် slot သို့ proposal state machine နှင့် interval summary recorder အကောင်အထည်ဖော်မှုများ။
- `Slot`၊ `Step`၊ `ValueKey`၊ `Proposal` နှင့် `PriorityRng`：log slot၊ logical step number၊ global value identifier၊ အလေးအနှက်အရ စီစဉ်ထားသော proposal များနှင့် deterministic random number generator များ။
- `ConsensusErr` နှင့် `ConsensusResult`：configuration validation၊ member set၊ payload အမြင့်ဆုံးကန့်သတ်ချက်၊ ကာလကုန်သွားသော snapshot နှင့် မတင်သွင်းရသေးသော compression စသည့် error များ

## အမှီအခို

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
