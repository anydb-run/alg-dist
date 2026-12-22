# quepaxa_io

Առանց IO-շարժիչի QuePaxa վկայական խմբի մեկշրջանակային կոնսենսուսային շարժիչ։

Իրադարձությունների մուտքի և գործողությունների ելքի միջոցով ցանցային ու պահեստավորման շերտերը անջատվում են․ նախընտրելի գլխավոր հանգույցը, երբ հակասություններ չկան, մեկ շրջանում կատարում է շքագրերի հաստատումը, իսկ հանգույցների մրցակցության կամ բաժանման վերականգնման դեպքում ինքնաբերաբար անցնում է բազմաշրջանակային պատահական առաջնահերթության զուգամիտման, աջակցելով սրտխփոցների հետապնդմանն ու կադրային կոմպրեսիայի տեղադրմանը։

## Օգտագործման օրինակ

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Վկայական խմբի յուրաքանչյուր հանգույցի համար նախաձևակերպել կրկնօրինակի վիճակային մեքենան։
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

  // Նախընտրելի գլխավոր հանգույցը մեկշրջանակային արագ ուղով անընդմեջ հաստատում է երկու հրահանգ։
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

  // Ստեղծել հաստատված շքագրերի կոմպրեսված կադրը և մաքրել պատմական լոգերը։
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

## Միջերեսի նկարագրություն

- `Replica`՝ առանց IO-շարժիչի վկայական խմբի կրկնօրինակի վիճակային մեքենա, որը `step` մեթոդով մշակում է `Input`-ը և վերադարձնում է `Action`-երի ցանկ, իսկ `compact_through` մեթոդով կրճատում է հաստատված շքագրերը։
- `ConsensusCfg` և `Snapshot`՝ վկայական խմբի կարգավորման պարամետրեր և հետ մնացած հանգույցների հետապնդման համար նախատեսված կադրի նկարագրական կառուցակարգ։
- `Input` և `Action`՝ արտաքին մուտքային իրադարձություններ (ցանցային ծրարներ, տրամաբանական ժամացույցի զարկեր, տեղային առաջարկներ, կադրերի տեղադրում) և կատարման ենթակա կողմնակի ազդեցություններ (պարկերի ուղարկում, հերթականությամբ հաստատում, կադրի պահանջում)։
- `Envelope` և `Msg`՝ հանգույցների միջև փոխանակվող գրառման հարցումներ, գրառման պատասխաններ, որոշման ծանուցումներ, հետապնդման և սրտխփանքի հաղորդագրություններ։
- `SlotProposer`, `Register` և `Summary`՝ մեկ սլոթի առաջարկի վիճակային մեքենայի և միջակայքի ամփոփագրության ձանձրոցի իրականացում։
- `Slot`, `Step`, `ValueKey`, `Proposal` և `PriorityRng`՝ լոգի սլոթ, տրամաբանական քայլի համար, արժեքի համընդհանուր նույնականացուցիչ, ըստ առաջնահերթության դասավորված առաջարկներ և որոշակի պատահական թվերի գեներատոր։
- `ConsensusErr` և `ConsensusResult`՝ կարգավորումների ստուգման, անդամների հավաքածուի, բեռի վերին սահմանի, ժամկետանց կադրերի և չներկայացված սեղմման սխալների սահմանումներ։

## Կախվածություններ

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
