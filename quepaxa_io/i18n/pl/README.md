# quepaxa_io

Silnik jednorundowego konsensusu dla grupy świadków QuePaxa bez sterownika IO.

Poprzez rozdzielenie sieci i warstwy przechowywania danych za pomocą zdarzeń wejściowych i akcji wyjściowych, preferowany węzeł główny zatwierdza sloty w jednej rundzie, gdy nie ma konfliktów; w przypadku rywalizacji między węzłami lub przywracania partycji automatycznie przełącza się na wielorundową konwergencję opartą na losowych priorytetach, a także obsługuje nadrabianie serduszek i instalację skompresowanych migawek.

## Przykład użycia

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Inicjalizacja maszyn stanów replik dla poszczególnych węzłów grupy świadków.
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

  // Preferowany węzeł główny kolejno zatwierdza dwa polecenia za pomocą szybkiej ścieżki jednokrotnej.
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

  // Generowanie skompresowanej migawki zatwierdzonych slotów i czyszczenie historycznych logów.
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

## Opis interfejsu

- `Replica`: maszyna stanów repliki grupy świadków bez IO, przetwarzająca `Input` za pomocą `step` i zwracająca listę `Action`; przycina zatwierdzone sloty za pomocą `compact_through`.
- `ConsensusCfg` i `Snapshot`: parametry konfiguracyjne grupy świadków oraz struktura opisująca migawki służące do nadrabiania zaległości przez opóźnione węzły.
- `Input` i `Action`: zewnętrzne zdarzenia wejściowe (koperty sieciowe, sygnały logicznego zegara, lokalne propozycje, instalacja migawek) oraz efekty uboczne do wykonania (wysyłanie pakietów, zatwierdzanie w kolejności, żądanie migawek).
- `Envelope` i `Msg`: komunikaty wymieniane między węzłami, w tym żądania zapisu, odpowiedzi na zapis, powiadomienia o decyzji, nadrabianie i serduszka.
- `SlotProposer`, `Register` i `Summary`: implementacja maszyny stanów propozycji pojedynczego slotu oraz rejestratora podsumowań przedziałów.
- `Slot`, `Step`, `ValueKey`, `Proposal` i `PriorityRng`: sloty logu, numery kroków logicznych, globalne identyfikatory wartości, propozycje posortowane według priorytetu oraz deterministyczny generator liczb losowych.
- `ConsensusErr` i `ConsensusResult`: definicje błędów dotyczące walidacji konfiguracji, zbioru członków, limitu ładunku, przeterminowanych migawek oraz niezatwierdzonej kompresji.

## Zależności

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
