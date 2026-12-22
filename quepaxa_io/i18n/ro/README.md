# quepaxa_io

Motor de consens într-o singură rundă pentru grupul de martori QuePaxa, fără driver de IO.

Decuplează stratul de rețea și stratul de stocare prin evenimente de intrare și acțiuni de ieșire; nodul primar preferat confirmă un slot într-o singură rundă atunci când nu există conflicte, revine automat la o convergență multi-rundă cu priorități aleatorii în caz de concurență între noduri sau de recuperare a partițiilor, și suportă recuperarea prin heartbeat și instalarea prin compresie a instantanelor.

## Exemplu de utilizare

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Inițializează mașina de stări a replicii pentru fiecare nod din grupul de martori.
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

  // Nodul primar preferat confirmă consecutiv două comenzi prin calea rapidă într-o singură rundă.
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

  // Generează o instantă comprimată a sloturilor confirmate și curăță jurnalul istoric.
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

## Descrierea interfețelor

- `Replica`: mașină de stări a replicii pentru grupul de martori, fără IO, care procesează `Input` prin `step` și returnează o listă de `Action`, și trunchiază sloturile deja confirmate prin `compact_through`.
- `ConsensusCfg` și `Snapshot`: parametrii de configurare ai grupului de martori și structura de descriere a instantanei folosită pentru recuperarea nodurilor rămase în urmă.
- `Input` și `Action`: evenimente de intrare externe (plicuri de rețea, ticuri ale ceasului logic, propuneri locale, instalare de instantane) și efecte secundare de executat (trimitere de pachete, confirmare ordonată, solicitare de instantane).
- `Envelope` și `Msg`: mesaje schimbate între noduri, incluzând cereri de înregistrare, răspunsuri la înregistrare, notificări de rezoluție, mesaje de recuperare și heartbeat.
- `SlotProposer`, `Register` și `Summary`: implementarea mașinii de stări pentru propunerea unui singur slot și a înregistratorului de rezumate de interval.
- `Slot`, `Step`, `ValueKey`, `Proposal` și `PriorityRng`: slotul de jurnal, numărul pasului logic, identificatorul global al valorii, propuneri sortate după prioritate și generator de numere aleatorii determinist.
- `ConsensusErr` și `ConsensusResult`: definiții ale erorilor privind validarea configurării, setul de membri, limita superioară a încărcăturii, instantane expirate și compresie neconfirmată.

## Dependențe

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
