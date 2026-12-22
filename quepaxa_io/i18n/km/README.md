# quepaxa_io

ម៉ាស៊ីនសន្តិសុទ្ធនៃក្រុមសាក្សី QuePaxa សម្រាប់មួយជុំ ដែលមិនដំណើរការតាមរយៈ IO។

បំបែកស្រទាប់បណ្តាញ និងស្រទាប់ផ្ទុកទិន្នន័យ តាមរយៈការបញ្ចូលព្រឹត្តិការណ៍ និងការចេញអាវុធ។ ថ្នាំងមេដែលជ្រើសរើសជាចម្បងផ្ញើស្លត់ក្នុងមួយជុំនៅពេលគ្មានការប៉ះទង្គិច ហើយដកខ្លួនដោយស្វ័យប្រវត្តិទៅកាន់ការរួមសម្រួលជាច្រើនជុំដោយអាទិភាពចៃដន្យ នៅពេលមានការប្រកួតប្រជែងរវាងថ្នាំង ឬការស្តារបណ្តាញក្រោយការបំបែក ព្រមទាំងគាំទ្រការតាមស្រទាប់សញ្ញាបេះដូង និងការដំឡើងស្នាប់សង្ខេប។

## ឧទាហរណ៍ប្រើប្រាស់

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // ចាប់ផ្តើមម៉ាស៊ីនស្ថានភាពកូពីសម្រាប់ថ្នាំងនីមួយៗក្នុងក្រុមសាក្សី។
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

  // ថ្នាំងមេដែលជ្រើសរើសជាចម្បងផ្ញើបញ្ជាពីរជាប់គ្នាតាមផ្លូវលឿនមួយជុំ។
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

  // បង្កើតស្នាប់សង្ខេបសម្រាប់ស្លត់ដែលបានផ្ញើរួច ហើយសម្អាតឡូហ្គារីបុរាណ។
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

## ការពិពណ៌នាអំពីចំណុចប្រាស់

- `Replica`៖ ម៉ាស៊ីនស្ថានភាពកូពីសម្រាប់ក្រុមសាក្សីដែលមិនដំណើរការតាមរយៈ IO ដែលដំណើរការ `Input` តាមរយៈ `step` ហើយត្រឡប់បញ្ជី `Action` ព្រមទាំងកាត់បង្រួមស្លត់ដែលបានផ្ញើរួចតាមរយៈ `compact_through`។
- `ConsensusCfg` និង `Snapshot`៖ ប៉ារ៉ាម៉ែត្រការកំណត់សម្រាប់ក្រុមសាក្សី និងរចនាសម្ព័
- `Input` និង `Action`៖ ព្រឹត្តិការណ៍បញ្ចូលពីខាងក្រៅ (ក្រដាសបណ្ដាញ, ការរំកិលម៉ោងតក្កវិជ្ជា, សំណើក្នុងមកាន់, ការដំឡើងស្នាប) និងផលវិបាកដែលមិនទាន់អនុវត្ត (ការផ្ញើក្រដាស, ការប្រគល់តាមលំដាប់, ការស្នើសុំស្នាប)។
- `Envelope` និង `Msg`៖ សារសុំកំណត់ត្រា, សារឆ្លើយតបកំណត់ត្រា, សារជូនដំណឹងសេចក្ដីសម្រេច, សារតាមដាន និងសារសញ្ញាបេះដូង ដែលត្រូវបានផ្លាស់ប្ដូររវាងថ្នាំង។
- `SlotProposer`、`Register` និង `Summary`៖ ការអនុវត្តម៉ាស៊ីនស្ថានភាពសំណើសម្រាប់ស្លត់តែមួយ និងឧបករណ៍កត់ត្រាសង្ខេបតាមចន្លោះ។
- `Slot`、`Step`、`ValueKey`、`Proposal` និង `PriorityRng`៖ ស្លត់កំណត់ត្រា, លេខជំហានតក្កវិជ្ជា, អត្តសញ្ញាណតម្លៃសកល, សំណើដែលចាត់តាមអាទិភាព និងឧបករណ៍បង្កើតចំនួនចៃដន្យដែលកំណត់ជាក់លាក់។
- `ConsensusErr` និង `ConsensusResult`៖ កំណត់កំហុសដូចជា ការផ្ទៀងផ្ទាត់ការកំណត់, រាមសមាជិក, ដែនកំណត់បន្ទុក, ស្នាបដែលផុតកំណត់ និងការបង្ហាប់ដែលមិនទាន់ប្រគល់។

## ភាពអាស្រ័យ

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
