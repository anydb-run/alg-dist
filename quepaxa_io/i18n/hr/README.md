# quepaxa_io

QuePaxa mehanizam konsenzusa za jednu rundu za skupinu svjedoka, bez IO upravljača.

Odvojenjem mrežnog i sloja pohrane putem ulaznih događaja i izlaznih radnji, prednostni glavni čvor u jednoj rundi predaje utor bez sukoba; pri nadmetanju čvorova ili oporavku particije automatski se prelazi na višerundno slaganje s nasumičnim prioritetima, uz podršku za sustizanje signalima srca i instalaciju komprimiranih snimaka.

## Primjer uporabe

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Inicijalizacija stanja replike za svaki čvor u skupini svjedoka.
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

  // Prednostni glavni čvor putem brzog puta u jednoj rundi uzastopno predaje dvije naredbe.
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

  // Generiranje komprimirane snimke predanih utora i čišćenje povijesnih dnevnika.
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

## Opis sučelja

- `Replica`: stanje replike skupine svjedoka bez IO; putem `step` obrađuje `Input` i vraća popis `Action`, a putem `compact_through` skraćuje predane utor.
- `ConsensusCfg` i `Snapshot`: parametri konfiguracije skupine svjedoka te struktura opisa snimke za sustizanje zaostalih čvorova.
- `Input` i `Action`: vanjski ulazni događaji (mrežne omotnice, taktovi logičkog sata, lokalne prijedloge, instalacija snimke) i nuspojave koje treba izvršiti (slanje poruka, redoslijedno predavanje, zahtjev za snimkom).
- `Envelope` i `Msg`: poruke koje se razmjenjuju između čvorova – zahtjevi za zabilješke, odgovori na zabilješke, obavijesti o odlukama, sustizanje i signali srca.
- `SlotProposer`, `Register` i `Summary`: implementacija stanja predlaganja za jedan utor te bilježnika sažetaka intervala.
- `Slot`, `Step`, `ValueKey`, `Proposal` i `PriorityRng`: utor dnevnika, broj logičke runde, globalni identifikator vrijednosti, prijedlozi poredani prema prioritetu i deterministički generator slučajnih brojeva.
- `ConsensusErr` i `ConsensusResult`: definicije pogrešaka za provjeru konfiguracije, skup članova, gornju granicu opterećenja, zastarjelu snimku i nedodano komprimiranje.

## Ovisnosti

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
