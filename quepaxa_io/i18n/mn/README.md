# quepaxa_io

IO драйвгүй QuePaxa гэрчлэлийн бүлгийн нэг ээлжит консенсусын хөдөлгүүр.

Үйл явдлын оролт ба үйлдлийн гаралтаар сүлжээ болон хадгалалтын давхаргыг салгах; гол зангилаа зөрчилгүй үед нэг ээлжинд слотыг баталгаажуулна, зангилаа хооронд өрсөлдөөн эсвэл хуваагдал нөхөгдөх үед санамсаргүй давуу эрэмбээр олон ээлжит нийцэлд автоматаар буцаж, зүрхний дохиогоор нэхэх болон агшин зурагт шахаж суулгахыг дэмжинэ.

## Хэрэглээний жишээ

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Гэрчлэлийн бүлгийн зангилаа бүрд репликийн төлөвийн машиныг анхдагч тохируулна.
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

  // Гол зангилаа нэг ээлжит хурдан замаар хоёр командыг дараалан баталгаажуулна.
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

  // Баталгаажсан слотын шахсан агшин зурагт үүсгэж, түүхэн логуудыг цэвэрлэнэ.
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

## Интерфейсийн тайлбар

- `Replica`: IO-гүй гэрчлэлийн бүлгийн репликийн төлөвийн машин бөгөөд `step` аргаар `Input`-ийг боловсруулж, `Action` жагсаалтыг буцаана; `compact_through` аргаар баталгаажсан слотуудыг таслан хасах боломжтой.
- `ConsensusCfg` болон `Snapshot`: гэрчлэлийн бүлгийн тохиргооны параметрүүд, мөн хоцорсон зангилаа нэхэхэд ашиглах агшин зурагтын тайлбарын бүтэц.
- `Input` болон `Action`: гадаад оролтын үйл явдлууд (сүлжээний бүрхүүл, логикийн цагийн цохилт, орон дэвшүүлэлт, агшин зурагт суулгах) болон гүйцэтгэх шаардлагатай хажуугийн нөлөөлөл (багц илгээх, дарааллаар баталгаажуулах, агшин зурагт хүсэх).
- `Envelope` болон `Msg`: зангилаа хооронд солилцох бүртгэлийн хүсэлт, бүртгэлийн хариу, шийдвэрийн мэдэгдэл, нэхэлт болон зүрхний дохионы мессежүүд.
- `SlotProposer`, `Register` болон `Summary`: нэг слотын саналын төлөвийн машин болон интервалын дүгнэлтийн бүртгэгчийн хэрэгжилт.
- `Slot`, `Step`, `ValueKey`, `Proposal` болон `PriorityRng`: логикийн слот, логикийн алхмын дугаар, утгын глобал танигч, давуу эрэмбээр эрэмбэлсэн саналууд болон детерминист санамсаргүй тоо үүсгэгч.
- `ConsensusErr` болон `ConsensusResult`: тохируулгын шалгалт, гишүүдийн багц, ачааллын дээд хязгаар, хугацаа нь өнгөрсөн агшин зурагт болон баталгаажуулаагүй шахалт зэрэг алдааны тодорхойлолтууд.

## Хамаарал

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
