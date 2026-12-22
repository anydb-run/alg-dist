# quepaxa_io

IO-ის გარეშე მუშა QuePaxa მოწმეთა ჯგუფის ერთრგოლიანი კონსენსუსის ძრავა.

ქსელისა და შენახვის ფენები ღონისძიებების შესვლასა და მოქმედებების გაყვანით ერთმანეთიდან განიცალკევებენ; პრიორიტეტული მთავარი კვანძი კონფლიქტის არარსებობისას ერთ რგოლში ატვირთავს სლოტს, ხოლო კვანძების კონკურენციის ან პარტიციის აღდგენის დროს ავტომატურად გადადის მრავალრგოლიან შემთხვევით პრიორიტეტებზე დაფუძნებულ კონვერგენციაზე; ასევე მხარს უჭერს გულისცემის მიდევნებასა და სნაპშოტის კომპრესიულ ინსტალაციას.

## გამოყენების მაგალითი

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // მოწმეთა ჯგუფის თითოეული კვანძისთვის რეპლიკის მდგომარეობის მანქანის ინიციალიზაცია.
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

  // პრიორიტეტული მთავარი კვანძი ერთრგოლიანი სწრაფი გზით ზედიზედ ატვირთავს ორ ბრძანებას.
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

  // ატვირთული სლოტების კომპრესიული სნაპშოტის გენერაცია და ისტორიული ჟურნალების გაწმენდა.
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

## ინტერფეისის აღწერა

- `Replica`: IO-ის გარეშე მოწმეთა ჯგუფის რეპლიკის მდგომარეობის მანქანა; `step`-ით მუშაობს `Input`-ს და აბრუნებს `Action`-ების სიას, ხოლო `compact_through`-ით ჭრის უკვე ატვირთულ სლოტებს.
- `ConsensusCfg` და `Snapshot`: მოწმეთა ჯგუფის კონფიგურაციის პარამეტრები და სნაპშოტის აღწერის სტრუქტურა, რომელიც ჩამორჩენილი კვანძების მიდევნებისთვის გამოიყენება.
- `Input` და `Action`: გარე შემავალი ღონისძიებები (ქსელის კონვერტები, ლოგიკური საათის იმპულსები, ადგილობრივი წინადადეგები, სნაპშოტის ინსტალაცია) და შესასრულებელი გვერდითი ეფექტები (შეტყობინებების გაგზავნა, თანმიმდევრული ატვირთვა, სნაპშოტის მოთხოვნა).
- `Envelope` და `Msg`: კვანძებს შორის გაცვლილი ჩანაწერის მოთხოვნები, ჩანაწერის პასუხები, გადაწყვეტილების შეტყობინებები, დევნისა და გულისცემის შეტყობინებები.
- `SlotProposer`, `Register` და `Summary`: ერთი სლოტის შემოთავაზების მდგომარეობის მანქანისა და დიაპაზონის შეჯამების ჩანაწერის რეალიზაცია.
- `Slot`, `Step`, `ValueKey`, `Proposal` და `PriorityRng`: ჟურნალის სლოტები, ლოგიკური ნაბიჯის ნომრები, გლობალური მნიშვნელობის იდენტიფიკატორი, პრიორიტეტის მიხედვით დალაგებული შემოთავაზებები და დეტერმინისტული შემთხვევითი რიცხვების გენერატორი.
- `ConsensusErr` და `ConsensusResult`: კონფიგურაციის შემოწმების, წევრთა ნაკრების, ტვირთის ზედა ზღვრის, ვეტერული სნეპშოტებისა და არგადაწყვეტილი კომპრესიის მსგავსი შეცდომების განსაზღვრები.

## დამოკიდებულებები

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
