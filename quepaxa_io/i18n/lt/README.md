# quepaxa_io

QuePaxa liudytojų grupės vieno rato konsensuso variklis be I/O tvarkyklių.

Naudodamas įvykių įvestį ir veiksmų išvestį, jis atskiria tinklo bei saugojimo sluoksnius. Pirminis pagrindinis mazgas, nesant konfliktų, vienu ratu pateikia lizdus; mazgams varžantis arba atkuriant skyrius, automatiškai pereina prie kelių ratų su atsitiktine prioritetų konvergencija, taip pat palaiko širdies plakimo pasivyjimą ir momentinių nuotraukų suspaudimo įdiegimą.

## Naudojimo pavyzdys

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Inicializuokite kiekvieno liudytojų grupės mazgo kopijos būsenos mašiną.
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

  // Pirminis pagrindinis mazgas per vieno rato greitąjį kelią nuosekliai pateikia dvi komandas.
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

  // Sugeneruokite pateiktų lizdų suspaustą momentinę nuotrauką ir išvalykite istorinius žurnalus.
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

## Sąsajos aprašymas

- `Replica`: liudytojų grupės kopijos būsenos mašina be I/O, kuri per `step` apdoroja `Input` ir grąžina `Action` sąrašą, o per `compact_through` apkarpo pateiktus lizdus.
- `ConsensusCfg` ir `Snapshot`: liudytojų grupės konfigūracijos parametrai bei momentinės nuotraukos aprašymo struktūra, skirta atsilikusiems mazgams pasivyti.
- `Input` ir `Action`: išoriniai įvesties įvykiai (tinklo vokai, loginio laikrodžio signalai, vietiniai pasiūlymai, momentinės nuotraukos diegimas) ir vykdytini šalutiniai poveikiai (pranešimų siuntimas, pateikimas eilės tvarka, momentinės nuotraukos užsakymas).
- `Envelope` ir `Msg`: tarp mazgų siunčiami įrašų užklausų, įrašų atsakymų, sprendimų pranešimų, pasivyjimo ir širdies plakimo pranešimai.
- `SlotProposer`, `Register` ir `Summary`: vieno lizdo pasiūlymų būsenos mašinos ir intervalo santraukų įrašytojo implementacija.
- `Slot`, `Step`, `ValueKey`, `Proposal` ir `PriorityRng`: žurnalo lizdai, loginiai žingsniai, pasauliniai reikšmių identifikatoriai, pagal prioritetą surūšiuoti pasiūlymai ir deterministinis atsitiktinių skaičių generatorius.
- `ConsensusErr` ir `ConsensusResult`: konfigūracijos patikros, narių rinkinio, apkrovos viršutinės ribos, pasibaigusio galiojimo momentinės nuotraukos ir nepateikto suspaudimo klaidų apibrėžimai.

## Priklausomybės

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
