# quepaxa_io

Motor konsensusi me një raund i QuePaxa-s për grupet e dëshmive, pa komponentë IO.

Ç’ndërlidh rrjetin dhe shtresën e ruajtjes përmes hyrjeve të ngjarjeve dhe daljeve të veprimeve; nodi kryesor i parapëlqyer dorëzon slot-in në një raund kur nuk ka konflikte, ndërsa gjatë konkurrencës ndërmjet noddëve ose rikuperimit të ndarjeve kthehet automatikisht në një proces shumëraundësh me prioritete të rastësishme për arritjen e konsensusit, duke mbështetur gjithashtu arritjen përmes sinjaleve të zemrës dhe instalimin e kompresimit të snapshot-eve.

## Shembull përdorimi

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Inicializoni makinën e shteteve të replikave për secilin nod të grupit të dëshmive.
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

  // Nodi kryesor i parapëlqyer dorëzon dy komanda radhazi përmes rrugës së shpejtë me një raund.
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

  // Gjeneroni një snapshot të kompresuar të slot-ave të dorëzuar dhe pastrojeni regjistrin historik.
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

## Përshkrimi i ndërfaqes

- `Replica`: Makinë shtetesh e replikës së grupit të dëshmive pa IO; përpunon `Input` përmes `step` dhe kthen një listë `Action`, ndërsa truncion slot-et e dorëzuara përmes `compact_through`.
- `ConsensusCfg` dhe `Snapshot`: Parametrat e konfigurimit të grupit të dëshmive dhe struktura përshkruese e snapshot-it për arritjen e noddëve prapambetur.
- `Input` dhe `Action`: Ngjarje hyrëse nga jashtë (mbështjellës rrjeti, tik-tak i orës logjike, propozime vendore, instalim snapshot-i) dhe efekte anësore për ekzekutim (dërgim paketash, dorëzim me radhë, kërkesë për snapshot).
- `Envelope` dhe `Msg`: Mesazhe të shkëmbyera ndërmjet noddëve për regjistrimin e kërkesave, përgjigjet e regjistrimit, njoftimet e vendimit, arritjen dhe sinjalet e zemrës.
- `SlotProposer`, `Register` dhe `Summary`: Implementimi i makinës së shteteve për propozimin e një slot-i dhe i regjistruesit të përmbledhjeve intervale.
- `Slot`, `Step`, `ValueKey`, `Proposal` dhe `PriorityRng`: Slot-i i regjistrit, numri i hapit logjik, identifikuesi global i vlerës, propozimi i renditur sipas përparësisë dhe gjeneratori determinist i numrave të rastësishëm.
- `ConsensusErr` dhe `ConsensusResult`: Përkufizime gabimesh për vërtetimin e konfigurimit, bashkësinë e anëtarëve, kufirin e ngarkesës, snapshot-in e skaduar dhe kompresimin e padorëzuar.

## Varësi

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
