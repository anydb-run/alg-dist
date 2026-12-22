# quepaxa_io

محرك إجماع أحادي الجولة لمجموعة شهود QuePaxa خالٍ من برامج تشغيل الإدخال/الإخراج.

يفصل بين طبقة الشبكة وطبقة التخزين عبر إدخال الأحداث وإخراج الإجراءات؛ تُقدّم العقدة الرئيسية المفضلة الخانات في جولة واحدة عند غياب التعارضات، وتعود تلقائيًا إلى تقارب متعدد الجولات ذي أولويات عشوائية عند تنافس العقد أو استعادة التقسيم، كما تدعم اللحاق عبر نبضات القلب وتثبيت اللقطات المضغوطة.

## مثال على الاستخدام

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // تهيئة آلة حالة النسخة لكل عقدة في مجموعة الشهود.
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

  // تُقدّم العقدة الرئيسية المفضلة أمرين متتاليين عبر المسار السريع أحادي الجولة.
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

  // إنشاء لقطة مضغوطة للخانات المقترحة وتنظيف السجل التاريخي.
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

## وصف الواجهات

- `Replica`: آلة حالة نسخة لمجموعة شهود خالية من الإدخال/الإخراج، تعالج `Input` عبر `step` وتُرجع قائمة من `Action`، وتقتطع الخانات المقترحة عبر `compact_through`.
- `ConsensusCfg` و`Snapshot`: معلمات التكوين لمجموعة الشهود وهيكل وصف اللقطة المُستخدم لحاق العقدة المتأخرة.
- `Input` و`Action`: أحداث الإدخال الخارجية (ظرف الشبكة، دقات الساعة المنطقية، المقترحات المحلية، تثبيت اللقطات) والآثار الجانبية المُستحقة للتنفيذ (إرسال الحزم، التقديم بالترتيب، طلب اللقطة).
- `Envelope` و`Msg`: الرسائل المتبادلة بين العقد — طلبات التسجيل، استجابات التسجيل، إشعارات القرار، رسائل اللحاق، ونبضات القلب.
- `SlotProposer` و`Register` و`Summary`: آلة حالة اقتراح الخانة الواحدة ومسجّل ملخّصات الفترات.
- `Slot` و`Step` و`ValueKey` و`Proposal` و`PriorityRng`: خانة السجل، رقم الخطوة المنطقية، معرّف القيمة العالمي، المقترحات المُرتّبة حسب الأولوية، ومولّد الأعداد العشوائية الحتمي.
- `ConsensusErr` و`ConsensusResult`: تعريفات أخطاء التحقق من التكوين، مجموعة الأعضاء، الحد الأقصى للحمل، اللقطات منتهية الصلاحية، والضغط غير المُقدَّم.

## التبعيات

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
