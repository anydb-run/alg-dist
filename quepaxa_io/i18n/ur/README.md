# quepaxa_io

بغیر IO ڈرائیور والے QuePaxa شہادت گروہ کے یک-دورانیہ اتفاقِ رائے انجن۔

واقعاتی ان پٹ اور عملی آؤٹ پٹ کے ذریعے نیٹ ورک اور اسٹوریج طبقات کو الگ کرتا ہے؛ ترجیحی ماسڈ نوڈ بغیر کسی تصادم کے ایک دور میں سلاٹ جمع کراتا ہے، جبکہ نوڈز کی مسابقت یا پارٹیشن بحالی پر خودکار طور پر متعدد ادوار میں بے ترتیب ترجیحی ہم آہنگی پر واپس آتا ہے، نیز ہارٹ بیٹ پیروی اور اسنیشاٹ کمپریشن انسٹالیشن کی حمایت بھی کرتا ہے۔

## استعمال کا نمونہ

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // شہادت گروہ کے ہر نوڈ کے لیے رپلیکا اسٹیٹ مشین کو انیشلائز کریں۔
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

  // ترجیحی ماسڈ نوڈ یک-دورانیہ تیز راستے کے ذریعے مسلسل دو کمانڈز جمع کرتا ہے۔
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

  // جمع شدہ سلاٹس کا کمپریسڈ اسنیشاٹ بنائیں اور تاریخی لاگ صاف کریں۔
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

## انٹرفیس کی وضاحت

- `Replica`：بغیر IO شہادت گروہ رپلیکا اسٹیٹ مشین، جو `step` کے ذریعے `Input` کو پروسیس کرکے `Action` کی فہرست واپس کرتی ہے، اور `compact_through` کے ذریعے جمع شدہ سلاٹس کو تراشتی ہے۔
- `ConsensusCfg` اور `Snapshot`：شہادت گروہ کے کنفیگریشن پیرامیٹرز اور پیچھے رہ گئے نوڈز کی پیروی کے لیے اسنیشاٹ کی تفصیلات۔
- `Input` اور `Action`：بیرونی ان پٹ واقعات (نیٹ ورک لفافے، منطقی گھڑی کے ٹک، مقامی تجاویز، اسنیشاٹ انسٹالیشن) اور انجام دینے کے لیے زیرِ التوا ضمنی اثرات (پیغام بھیجنا، ترتیب وار جمع کرانا، اسنیشاٹ کی درخواست)۔
- `Envelope` اور `Msg`：نوڈز کے درمیان تبادلے جانے والے ریکارڈ درخواست، ریکارڈ جواب، فیصلے کی اطلاعات، پیروی اور ہارٹ بیٹ پیغامات۔
- `SlotProposer`، `Register` اور `Summary`：یک-سلاٹ تجویز اسٹیٹ مشین اور وقفے کے خلاصے کے ریکارڈر کا نفاذ۔
- `Slot`، `Step`، `ValueKey`، `Proposal` اور `PriorityRng`：لاگ سلاٹ، منطقی قدم کی نمبر، عالمی قدر کی شناخت، ترجیح کے مطابق مرتب تجاویز اور تعیناتی بے ترتیب عدد جنریٹر۔
- `ConsensusErr` اور `ConsensusResult`：کنفیگریشن کی جانچ، ممبران کا مجموعہ، لوڈ کی حد، منقضی اسنیشاٹ اور غیر جمع شدہ کمپریشن جیسے اخطاء کی تعریفیں۔

## انحصارات

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
