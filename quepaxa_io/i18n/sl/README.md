# quepaxa_io

QuePaxa-ov enorundinski konsenzusni mehanizem za pričevalno skupino brez vhodno-izhodnih gonilnikov.

Z ločitvijo omrežja in sloja shranjevanja prek vhodnih dogodkov ter izhodnih dejanj prednostni glavni vozlič ob odsotnosti konfliktov v eni rundi potrdi reže; ob konkurenci med vozlišči ali obnovitvi delitve pa se samodejno vrne k večrundnemu konvergiranju z naključno dodeljeno prednostjo. Podpira tudi dohitevanje prek signalov srčnega utripa in nameščanje stisnjenih posnetkov stanja.

## Primer uporabe

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Inicializirajte stanjski stroj replik za vsako vozlišče pričevalne skupine.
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

  // Prednostni glavni vozlič prek hitre enorundinske poti zaporedoma potrdi dve ukazni zahtevi.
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

  // Ustvarite stisnjen posnetek stanja za potrjene reže in počistite zgodovinske dnevnike.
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

## Opis vmesnikov

- `Replica`: stanjski stroj replike pričevalne skupine brez vhodno-izhodnih gonilnikov, ki prek `step` obdeluje `Input` in vrača seznam `Action`, prek `compact_through` pa skrajša potrjene reže.
- `ConsensusCfg` in `Snapshot`: parametri konfiguracije pričevalne skupine ter struktura, ki opisuje posnetek stanja za dohitevanje zaostalih vozlišč.
- `Input` in `Action`: zunanji vhodni dogodki (omrežni ovojnici, utiki logične ure, lokalne predloge, nameščanje posnetkov stanja) ter neželene stranske učinke, ki jih je treba izvesti (pošiljanje paketov, zaporedno potrjevanje, zahtevanje posnetkov stanja).
- `Envelope` in `Msg`: sporočila, ki jih vozlišča medsebojno izmenjujejo, vključno z zahtevami za zapis, odgovori na zapise, obvestili o sklepih, dohitevanjem in signali srčnega utripa.
- `SlotProposer`, `Register` in `Summary`: implementacija stanjskega stroja za predlaganje posamezne reže ter beležnika intervalnih povzetkov.
- `Slot`, `Step`, `ValueKey`, `Proposal` in `PriorityRng`: dnevniška reža, številka logičnega koraka, globalni identifikator vrednosti, predlogi, razporejeni po prednostnem redu, ter deterministični generator naključnih števil.
- `ConsensusErr` in `ConsensusResult`: opisi napak, povezanih z validacijo konfiguracije, množico članov, zgornjo mejo obremenitve, zastarelimi posnetki stanja in nestisnjenimi nepotrjenimi zapisi.

## Odvisnosti

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
