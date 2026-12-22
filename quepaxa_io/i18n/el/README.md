# quepaxa_io

Μηχανή συναίνεσης ενός γύρου για ομάδα μαρτύρων QuePaxa χωρίς πρόγραμμα οδήγησης I/O.

Αποσυνδέει τη δικτυακή και τη στρώση αποθήκευσης μέσω εισόδων συμβάντων και εξόδων ενεργειών. Ο προτιμώμενος κύριος κόμβος υποβάλλει τη θέση σε έναν γύρο όταν δεν υπάρχουν συγκρούσεις· σε περίπτωση ανταγωνισμού κόμβων ή αποκατάστασης διαμέρισης, επιστρέφει αυτόματα σε σύγκλιση πολλαπλών γύρων με τυχαία προτεραιότητα, ενώ υποστηρίζει αναπλήρωση heartbeat και εγκατάσταση συμπιεσμένων στιγμιοτύπων.

## Παράδειγμα χρήσης

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Αρχικοποίηση της μηχανής κατάστασης αντιγράφου για κάθε κόμβο της ομάδας μαρτύρων.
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

  // Ο προτιμώμενος κύριος κόμβος υποβάλλει διαδοχικά δύο εντολές μέσω της γρήγορης διαδρομής ενός γύρου.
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

  // Δημιουργία συμπιεσμένου στιγμιοτύπου των υποβληθεισών θέσεων και εκκαθάριση του ιστορικού αρχείου καταγραφής.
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

## Περιγραφή διεπαφών

- `Replica`: Μηχανή κατάστασης αντιγράφου ομάδας μαρτύρων χωρίς I/O, η οποία επεξεργάζεται το `Input` μέσω του `step` και επιστρέφει λίστα `Action`, ενώ περικόπτει τις υποβληθείσες θέσεις μέσω του `compact_through`.
- `ConsensusCfg` και `Snapshot`: Παράμετροι διαμόρφωσης ομάδας μαρτύρων και δομή περιγραφής στιγμιοτύπου για αναπλήρωση καθυστερημένων κόμβων.
- `Input` και `Action`: Εξωτερικά συμβάντα εισόδου (φακέλος δικτύου, χτύπημα λογικού ρολογιού, τοπική πρόταση, εγκατάσταση στιγμιοτύπου) και παρενέργειες προς εκτέλεση (αποστολή πακέτου, διαδοχική υποβολή, αίτημα στιγμιοτύπου).
- `Envelope` και `Msg`: Μηνύματα ανταλλαγής μεταξύ κόμβων — αιτήματα καταγραφής, αποκρίσεις καταγραφής, ειδοποιήσεις αποφάσεων, μηνύματα αναπλήρωσης και heartbeat.
- `SlotProposer`, `Register` και `Summary`: Υλοποίηση μηχανής κατάστασης πρότασης μίας θέσης και καταγραφέα περιλήψεων διαστήματος.
- `Slot`, `Step`, `ValueKey`, `Proposal` και `PriorityRng`: Θέση αρχείου καταγραφής, αριθμός λογικού βήματος, καθολικός αναγνωριστικός τιμής, πρόταση ταξινομημένη κατά προτεραιότητα και γεννήτρια ντετερμινιστικών τυχαίων αριθμών.
- `ConsensusErr` και `ConsensusResult`: Ορισμοί σφαλμάτων — επαλήθευση διαμόρφωσης, σύνολο μελών, όριο φορτίου, ληγμένο στιγμιότυπο και μη υποβληθείσα συμπίεση.

## Εξαρτήσεις

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
