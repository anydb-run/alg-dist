# quepaxa_io

IO-draiverita QuePaxa tunnistajagrupi ühevooruline konsensusmootor.

Lahutab sündmuste sisendite ja toimingute väljundite kaudu võrgu- ja salvestuskihi; eelistatud peasõlm kinnitab konfliktide puudumisel ühes voorus loose, sõlmede konkureerimise või partitsiooni taastumise korral taandub automaatselt mitmevoorulisele juhusliku prioriteediga konvergentsele ning toetab südamelöögi järeljõudmist ja tihendatud hetktõmmise paigaldamist.

## Kasutusnäide

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Initsialiseeri tunnistajagrupi iga sõlme jaoks koopia olekumasin.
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

  // Eelistatud peasõlm kinnitab ühe vooru kiirteel järjest kaks käsku.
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

  // Loob kinnitatud slottide tihendatud hetktõmmise ja puhastab ajaloolised logid.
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

## Liidese kirjeldus

- `Replica`: IO-ta tunnistajarühma replika olekumasin, mis töötleb `Input`-i `step`-i kaudu ja tagastab `Action`-ite loendi ning kärbib `compact_through`-i abil kinnitatud slotid.
- `ConsensusCfg` ja `Snapshot`: tunnistajarühma konfiguratsiooniparameetrid ning mahajäänud sõlmede järelejõudmiseks kasutatav hetktõmmise kirjeldusstruktuur.
- `Input` ja `Action`: välised sisendsündmused (võrgukonverdid, loogilise kella tiksud, kohalikud ettepanekud, hetktõmmise paigaldamine) ja täitmisel olevad kõrvalmõjud (pakettide saatmine, järjekorras kinnitamine, hetktõmmise taotlemine).
- `Envelope` ja `Msg`: sõlmedevahelised kirjetaotlused, kirjevastused, otsuseteatised, järelejõudmis- ja pulsisõnumid.
- `SlotProposer`, `Register` ja `Summary`: ühe sloti ettepaneku olekumasina ning intervalli kokkuvõtte logija rakendus.
- `Slot`, `Step`, `ValueKey`, `Proposal` ja `PriorityRng`: logislotid, loogiline sammunumber, ülemaailmne väärtuseidentifikaator, prioriteedi järgi järjestatud ettepanekud ja deterministlik juhuarvugeneraator.
- `ConsensusErr` ja `ConsensusResult`: konfiguratsiooni valideerimise, liikmete hulga, koormuse ülempiiri, aegunud hetktõmmiste ja kinnitamata tihendamise jms vigade määratlused.

## Sõltuvused

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
