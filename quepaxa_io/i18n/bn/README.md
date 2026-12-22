# quepaxa_io

IO-বিনা QuePaxa সাক্ষী গ্রুপের এক-রাউন্ড কনসেনসাস ইঞ্জিন।

ইভেন্ট ইনপুট ও অ্যাকশন আউটপুটের মাধ্যমে নেটওয়ার্ক ও স্টোরেজ স্তরকে পৃথক করা হয়; পছন্দসই প্রধান নোড সংঘাতহীন অবস্থায় এক রাউন্ডে স্লট কমিট করে, নোড প্রতিযোগিতা বা পার্টিশন পুনরুদ্ধারে স্বয়ংক্রিয়ভাবে বহু-রাউন্ড দৈব-অগ্রাধিকার কনভার্জেন্সে ফিরে যায় এবং হার্টবিট ক্যাচ-আপ ও স্ন্যাপশট কমপ্রেশন ইনস্টল সমর্থন করে।

## ব্যবহারের উদাহরণ

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // সাক্ষী গ্রুপের প্রতিটি নোডের জন্য রেপ্লিকা স্টেট মেশিন ইনিশিয়ালাইজ করা হয়।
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

  // পছন্দসই প্রধান নোড এক-রাউন্ডের দ্রুত পথের মাধ্যমে টানা দুটি কমান্ড কমিট করে।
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

  // কমিট করা স্লটগুলোর কমপ্রেসড স্ন্যাপশট তৈরি করে এবং ঐতিহাসিক লগ পরিষ্কার করা হয়।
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

## ইন্টারফেস বিবরণ

- `Replica`: IO-বিনা সাক্ষী গ্রুপের রেপ্লিকা স্টেট মেশিন; `step`-এর মাধ্যমে `Input` প্রসেস করে `Action`-এর তালিকা ফেরত দেয় এবং `compact_through`-এর মাধ্যমে কমিট করা স্লট ট্রাঙ্কেট করে।
- `ConsensusCfg` ও `Snapshot`: সাক্ষী গ্রুপের কনফিগারেশন প্যারামিটার এবং পিছিয়ে পড়া নোডের ক্যাচ-আপের জন্য ব্যবহৃত স্ন্যাপশট বিবরণী কাঠামো।
- `Input` ও `Action`: বাহ্যিক ইনপুট ইভেন্ট (নেটওয়ার্ক এনভেলপ, লজিক্যাল ক্লক টিক, স্থানীয় প্রস্তাব, স্ন্যাপশট ইনস্টলেশন) এবং নিষ্পাদনযোগ্য পার্শ্বপ্রভাব (প্যাকেট পাঠানো, ক্রমানুসারে কমিট, স্ন্যাপশট অনুরোধ)।
- `Envelope` ও `Msg`: নোডগুলোর মধ্যে বিনিময়কৃত রেকর্ড অনুরোধ, রেকর্ড প্রতিক্রিয়া, সিদ্ধান্ত-অবহিতকরণ, ক্যাচ-আপ ও হার্টবিট বার্তা।
- `SlotProposer`, `Register` ও `Summary`: একক-স্লট প্রস্তাব স্টেট মেশিন এবং ইন্টারভাল সারসংক্ষেপ রেকর্ডারের বাস্তবায়ন।
- `Slot`, `Step`, `ValueKey`, `Proposal` ও `PriorityRng`: লগ স্লট, লজিক্যাল স্টেপ নম্বর, গ্লোবাল মান শনাক্তকারী, অগ্রাধিকার অনুসারে সাজানো প্রস্তাব এবং নির্ধারক দৈব-সংখ্যা জেনারেটর।
- `ConsensusErr` ও `ConsensusResult`: কনফিগারেশন ভ্যালিডেশন, সদস্য সেট, পেলোড সীমা, মেয়াদোত্তীর্ণ স্ন্যাপশট এবং কমিট-বিহীন কমপ্রেশনসহ ত্রুটির সংজ্ঞা।

## নির্ভরতা

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
