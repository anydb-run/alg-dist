# quepaxa_io

IO meghajtó nélküli QuePaxa tanúcsoport-egykörös konszenzusmotor.

Esemény-alapú bemenettel és művelet-alapú kimenettel szétválasztja a hálózati és a tárolási réteget. Az elsődleges vezető csomópont ütközés hiányában egyetlen körben véglegesíti a rést; csomópontversengés vagy partíció helyreállítása esetén automatikusan többkörös, véletlenszerű prioritású konvergenciára vált. Támogatja a heartbeat-alapú utolérést és a tömörített pillanatkép telepítését.

## Használati példa

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Inicializálja a tanúcsoport minden csomópontjának replikamállapot-gépét.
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

  // Az elsődleges vezető csomópont az egykörös gyors útvonalon egymás után két parancsot véglegesít.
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

  // Létrehozza a véglegesített rések tömörített pillanatképét, majd megtisztítja a napló előzményeit.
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

## API ismertető

- `Replica`: IO nélküli tanúcsoport-egység replikamállapot-gépe, amely a `step` segítségével feldolgozza az `Input` eseményeket és `Action` listát ad vissza; a `compact_through` segítségével visszavágja a véglegesített réseket.
- `ConsensusCfg` és `Snapshot`: a tanúcsoport konfigurációs paraméterei, valamint a lemaradt csomópontok utoléréséhez szolgáló pillanatképleíró szerkezet.
- `Input` és `Action`: külső bemeneti események (hálózati boríték, logikai óraütés, helyi javaslat, pillanatkép-telepítés), valamint végrehajtandó mellékhatások (csomagküldés, sorrend szerinti véglegesítés, pillanatkérés).
- `Envelope` és `Msg`: a csomópontok közötti kicserélt rekordkérés, rekordválasz, határozati értesítés, utolérési és heartbeat-üzenetek.
- `SlotProposer`, `Register` és `Summary`: egy rést kezelő javaslati állapotgép és intervallum-összefoglaló naplózó megvalósításai.
- `Slot`, `Step`, `ValueKey`, `Proposal` és `PriorityRng`: naplórések, logikai lépésszámok, globális értékkulcsok, prioritás szerint rendezett javaslatok, illetve determinisztikus véletlenszám-generátor.
- `ConsensusErr` és `ConsensusResult`: konfiguráció-ellenőrzési, tagcsoport-, terhelési-korlát-, lejárt pillanatkép- és véglegesítetlen tömörítésbeli hibák definíciói.

## Függőségek

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
