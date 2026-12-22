# quepaxa_io

Jednorundový konsenzuálny mechanizmus QuePaxa pre svedeckú skupinu bez I/O ovládačov.

Prostredníctvom oddelenia sieťovej a ukladacej vrstvy pomocou vstupných udalostí a výstupných akcií preferovaný primárny uzol pri absencii konfliktov odovzdá slot v jednom kole; pri súboji uzlov alebo obnove po rozdelení siete sa automaticky prepne na viackolové zbiehanie založené na náhodnej priorite a podporuje dobiehanie pomocou signálov heartbeat a inštaláciu komprimovaných snímok.

## Príklad použitia

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Inicializujte stavové automaty replík pre jednotlivé uzly svedeckej skupiny.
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

  // Preferovaný primárny uzol prostredníctvom jednorundovej rýchlej cesty postupne odovzdá dva príkazy.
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

  // Vytvorte komprimovanú snímku odovzdaných slotov a vyčistite historické protokoly.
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

## Popis rozhraní

- `Replica`: stavový automat repliky svedeckej skupiny bez I/O, ktorý prostredníctvom `step` spracúva `Input` a vracia zoznam `Action` a prostredníctvom `compact_through` osekáva odovzdané sloty.
- `ConsensusCfg` a `Snapshot`: parametre konfigurácie svedeckej skupiny a štruktúra opisujúca snímku určená na dobiehanie zaostávajúcich uzlov.
- `Input` a `Action`: externé vstupné udalosti (sieťové obálky, tiky logických hodín, lokálne návrhy, inštalácie snímok) a čakajúce vedľajšie účinky (odosielanie správ, odovzdávanie v správnom poradí, žiadosti o snímky).
- `Envelope` a `Msg`: správy vymieňané medzi uzlami, vrátane záznamových žiadostí, záznamových odpovedí, oznámení o rozhodnutí, správ na dobiehanie a signálov heartbeat.
- `SlotProposer`, `Register` a `Summary`: implementácia stavového automatu pre návrh jedného slotu a záznamníka súhrnných údajov o intervaloch.
- `Slot`, `Step`, `ValueKey`, `Proposal` a `PriorityRng`: logické sloty, čísla logických krokov, globálne identifikátory hodnôt, návrhy zoradené podľa priority a deterministický generátor náhodných čísel.
- `ConsensusErr` a `ConsensusResult`: definície chýb vrátane overenia konfigurácie, množiny členov, horného limitu záťaže, zastaraných snímok a neodovzdaných komprimácií.

## Závislosti

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
