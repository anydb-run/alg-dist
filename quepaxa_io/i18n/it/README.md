# quepaxa_io

Motore di consenso a round unico per gruppi di testimoni QuePaxa senza driver di I/O.

Disaccoppia il livello di rete da quello di archiviazione tramite input di eventi e output di azioni; il nodo primario preferito invia lo slot in un unico round quando non vi sono conflitti, mentre in caso di competizione tra nodi o ripristino di partizioni ritorna automaticamente a una convergenza multi-round basata su priorità casuali, supportando inoltre il recupero tramite heartbeat e l'installazione di snapshot compressi.

## Esempio di utilizzo

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Inizializza la macchina a stati replica per ciascun nodo del gruppo di testimoni.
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

  // Il nodo primario preferito invia due comandi consecutivi tramite il percorso rapido a round unico.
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

  // Genera uno snapshot compresso degli slot confermati e pulisce i log storici.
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

## Descrizione delle interfacce

- `Replica`: macchina a stati replica per il gruppo di testimoni senza I/O; elabora gli `Input` tramite `step` e restituisce una lista di `Action`, mentre tramite `compact_through` tronca gli slot confermati.
- `ConsensusCfg` e `Snapshot`: parametri di configurazione del gruppo di testimoni e struttura descrittiva degli snapshot utilizzata per il recupero dei nodi in ritardo.
- `Input` e `Action`: eventi di input esterni (envelope di rete, tick del clock logico, proposte locali, installazione di snapshot) e effetti collaterali da eseguire (invio di pacchetti, invio ordinato, richiesta di snapshot).
- `Envelope` e `Msg`: messaggi scambiati tra nodi, tra cui richieste registrate, risposte registrate, notifiche di decisione, messaggi di recupero e heartbeat.
- `SlotProposer`, `Register` e `Summary`: implementazione della macchina a stati per la proposta di uno slot e del registratore di riepiloghi per intervallo.
- `Slot`, `Step`, `ValueKey`, `Proposal` e `PriorityRng`: slot del log, numero di passo logico, identificatore globale del valore, proposte ordinate per priorità e generatore di numeri casuali deterministico.
- `ConsensusErr` e `ConsensusResult`: definizioni degli errori relative a validazione della configurazione, insieme di membri, limite massimo del payload, snapshot scaduti e compressione non confermata.

## Dipendenze

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
