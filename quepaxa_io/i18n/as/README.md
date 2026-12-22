# quepaxa_io

IO-বিহীন QuePaxa সাক্ষী-দলৰ এক-পৰ্যায়ী সন্মতি ইঞ্জিন।

ইভেণ্ট-ইনপুট আৰু ক্ৰিয়া-আউটপুটৰ জৰিয়তে নেটৱৰ্ক আৰু ষ্ট'ৰেজ স্তৰক পৃথক কৰা হয়; কোনো সংঘাত নথকা অৱস্থাত পছন্দমত মূল ন'ডে এক পৰ্যায়তে ছ্লট জ

## ব্যৱহাৰৰ উদাহৰণ

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // সাক্ষী গোটৰ প্ৰতিটো ন'ডৰ বাবে ৰেপ্লিকা ষ্টেট মে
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

  // প্ৰাধান্যপ্ৰাপ্ত প্ৰধান ন'ডে এক পাকৰ দ্ৰুত পথৰ মাজেৰে দুটা কমাণ্ড পৰস্পৰলগা জমা দিয়ে।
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

  // জমা দিয়া স্লটৰ সংকুচিত স্নেপশট সৃষ্টি কৰি পূৰ্বৱৰ্তী লগ চিৰুং কৰা হয়।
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

## ইণ্টাৰফেচৰ বিৱৰণ

- `Replica`：IO-বিহীন সাক্ষী-গোটৰ ৰিপ্লিকা স্টেট-মেশিন, `step` ৰ জৰিয়তে `Input` প্ৰক্ৰিয়াকৰণ কৰি `Action` তালিকা ঘূৰাই দিয়ে, `compact_through` ৰ জৰিয়তে জমা দিয়া স্লট কাটি পেলায়।
- `ConsensusCfg` আৰু `Snapshot`：সাক্ষী-গোটৰ কনফিগাৰেচন প্যাপৰামিটাৰ আৰু পিছত থকা ন'ডেৰ পিছত পৰা অৱস্থাৰ পৰা উঠি আহিবলৈ ব্যৱহাৰ কৰা স্নেপশটৰ বিৱৰণ গঠন।
- `Input` আৰু `Action`：বাহ্যিক ইনপুট ইভেণ্ট (নেটৱৰ্ক এনভেলপ, ল'জিকেল ক্লক টিক, স্থানীয় প্ৰস্তাৱ, স্নেপশট স্থাপন) আৰু কাৰ্যকৰী কৰিব লাগা প্ৰতি-প্ৰভাৱ (পেকেট পঠিয়াওঁ, ক্ৰম অনুসৰি জমা দিয়, স্নেপশট বিচাৰ)।
- `Envelope` আৰু `Msg`：ন'ডসমূহৰ মাজত বিনিময় হোৱা ৰেকৰ্ডৰ অনুৰোধ, ৰেকৰ্ডৰ উত্তৰ, সিদ্ধান্তৰ সূচনা, পিছত পৰা অৱস্থাৰ পৰা উঠি আহোৱা আৰু হাৰ্টবিট বাৰ্তা।
- `SlotProposer`, `Register` আৰু `Summary`：একক-স্লট প্ৰস্তাৱকৰ স্টেট-মেশিন আৰু অৱতৰাল সাৰাংশ ৰেকৰ্ডাৰৰ কাৰ্যান্বয়ন।
- `Slot`, `Step`, `ValueKey`, `Proposal` আৰু `PriorityRng`：লগ স্লট, ল'জিকেল পদ-নম্বৰ, সামগ্ৰিক মানৰ চিহ্ন, অগ্ৰাধিকাৰ অনুসৰি ক্ৰমণ্বয়ে সজিল প্ৰস্তাৱ আৰু নিৰ্ধাৰিত যাদৃচ্ছিক সংখ্যা উৎপাদক।
- `ConsensusErr` আৰু `ConsensusResult`：কনফিগাৰেচন প্ৰমাণ, সদস্য সেট, ল'ডৰ সৰ্বোচ্চ সীমা, মেয়াদোত্তীৰ্ণ স্নেপশট আৰু জমা নদিয়া কম্প্ৰেছন আদি ত্ৰুটিৰ সংজ্ঞা।

## নিৰ্ভৰশীলতা

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
