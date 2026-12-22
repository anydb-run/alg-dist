# quepaxa_io

Motor de consens d'una sola ronda de QuePaxa per a grups de testimonis, sense dependència d'IO.

Desacobla la capa de xarxa i la capa d'emmagatzematge mitjançant l'entrada d'esdeveniments i la sortida d'accions; el node primari preferent envia els espais en una sola ronda quan no hi ha conflictes, i torna automàticament a una convergència multironda amb prioritats aleatòries quan hi ha competència entre nodes o recuperació de partició; també admet la recuperació mitjançant senyals de vida i la instal·lació d'instananis comprimits.

## Exemple d'ús

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Inicialitza la màquina d'estats de còpia per a cada node del grup de testimonis.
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

  // El node primari preferent envia dues comandes consecutives mitjançant el camí ràpid d'una sola ronda.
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

  // Genera un instantani comprimit dels espais ja enviats i neteja els registres històrics.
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

## Descripció de les interfícies

- `Replica`: màquina d'estats de còpia del grup de testimonis sense IO; processa `Input` mitjançant `step` i retorna una llista d'`Action`, i escurça els espais ja enviats mitjançant `compact_through`.
- `ConsensusCfg` i `Snapshot`: paràmetres de configuració del grup de testimonis i estructura de descripció d'instanani destinada a la recuperació dels nodes endarrerits.
- `Input` i `Action`: esdeveniments d'entrada externs (sobres de xarxa, tics del rellotge lògic, propostes locals, instal·lació d'instanani) i efectes secundaris pendents d'execució (enviament de paquets, enviament seqüencial, sol·licitud d'instanani).
- `Envelope` i `Msg`: missatges intercanviats entre nodes per a sol·licituds de registre, respostes de registre, notificacions de resolució, recuperació i senyals de vida.
- `SlotProposer`, `Register` i `Summary`: implementació de la màquina d'estats de proposta per a un sol espai i del registrador de resums d'interval.
- `Slot`, `Step`, `ValueKey`, `Proposal` i `PriorityRng`: espai de registre, número de pas lògic, identificador global de valor, proposta ordenada per prioritat i generador de nombres aleatoris determinista.
- `ConsensusErr` i `ConsensusResult`: definicions d'errors relacionades amb la validació de la configuració, el conjunt de membres, el límit màxim de càrrega, els instanis caducats i la compressió no enviada.

## Dependències

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
