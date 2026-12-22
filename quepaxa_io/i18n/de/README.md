# quepaxa_io

QuePaxa-Zeugengruppe-Konsens-Engine ohne IO-Treiber für eine einzige Runde.

Durch die Entkopplung von Netzwerk- und Speicherschichten mittels Ereignis-Eingaben und Aktions-Ausgaben sendet der bevorzugte Primärknoten bei Konfliktfreiheit Slots in einer einzigen Runde ein. Bei Knotenkonkurrenz oder Wiederherstellung nach Partitionen fällt das System automatisch auf eine mehrstufige Konvergenz mit zufälliger Priorität zurück. Zudem werden Heartbeat-Nachholvorgänge sowie die Installation komprimierter Snapshots unterstützt.

## Anwendungsbeispiel

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Initialisiert den Replika-Zustandsautomaten für jeden Knoten der Zeugengruppe.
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

  // Der bevorzugte Primärknoten sendet über den schnellen Ein-Runden-Pfad zwei Befehle nacheinander ein.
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

  // Erzeugt einen komprimierten Snapshot der bereits bestätigten Slots und bereinigt die historischen Logs.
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

## Schnittstellenbeschreibung

- `Replica`: Zustandsautomat für Replikas einer Zeugengruppe ohne IO. Verarbeitet `Input` über `step` und gibt eine Liste von `Action`-Elementen zurück. Schneidet bereits bestätigte Slots mit `compact_through` ab.
- `ConsensusCfg` und `Snapshot`: Konfigurationsparameter für die Zeugengruppe sowie eine Struktur zur Beschreibung von Snapshots für das Nachholen von zurückgebliebenen Knoten.
- `Input` und `Action`: Externe Eingabeereignisse (Netzwerk-Enveloppen, Logik-Taktimpulse, lokale Vorschläge, Snapshot-Installationen) sowie auszuführende Nebeneffekte (Paketsendungen, sequenzielle Bestätigungen, Snapshot-Anfragen).
- `Envelope` und `Msg`: Nachrichten, die zwischen Knoten ausgetauscht werden, darunter aufgezeichnete Anfragen, aufgezeichnete Antworten, Beschlussbenachrichtigungen, Nachholvorgänge und Heartbeats.
- `SlotProposer`, `Register` und `Summary`: Implementierung eines Zustandsautomaten für die Vorschlagsstellung in einzelnen Slots sowie eines Protokollers für Intervallzusammenfassungen.
- `Slot`, `Step`, `ValueKey`, `Proposal` und `PriorityRng`: Log-Slots, logische Schrittnummern, globale Wertbezeichner, nach Priorität sortierte Vorschläge sowie ein deterministischer Zufallszahlengenerator.
- `ConsensusErr` und `ConsensusResult`: Fehlerdefinitionen für Konfigurationsprüfungen, Mitgliedergruppen, Lastobergrenzen, abgelaufene Snapshots und nicht bestätigte Komprimierungen.

## Abhängigkeiten

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
