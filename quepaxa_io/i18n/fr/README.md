# quepaxa_io

Moteur de consensus en une seule passe pour un groupe de témoins QuePaxa, sans pilote d'E/S.

En découplant le réseau et la couche de stockage par des entrées d'événements et des sorties d'actions, le nœud primaire de premier choix valide les créneaux en une seule passe en l'absence de conflits, bascule automatiquement vers une convergence multipasse à priorités aléatoires en cas de compétition entre nœuds ou de reprise après partition, et prend en charge le rattrapage par battements de cœur ainsi que l'installation d'instantanés compressés.

## Exemple d'utilisation

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Initialiser la machine à états de réplication pour chaque nœud du groupe de témoins.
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

  // Le nœud primaire de premier choix soumet consécutivement deux commandes via le chemin rapide en une seule passe.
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

  // Générer un instantané compressé des créneaux validés et purger les journaux historiques.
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

## Description des interfaces

- `Replica` : machine à états de réplication pour groupe de témoins sans E/S, qui traite les `Input` via `step` et renvoie une liste d'`Action`, et qui tronque les créneaux validés via `compact_through`.
- `ConsensusCfg` et `Snapshot` : paramètres de configuration du groupe de témoins et structure de description d'instantané destinée au rattrapage des nœuds en retard.
- `Input` et `Action` : événements d'entrée externes (enveloppes réseau, ticks d'horloge logique, propositions locales, installation d'instantané) et effets secondaires à exécuter (envoi de paquets, soumission ordonnée, requête d'instantané).
- `Envelope` et `Msg` : messages échangés entre nœuds, comprenant les requêtes de journal, les réponses de journal, les notifications de décision, les messages de rattrapage et les battements de cœur.
- `SlotProposer`, `Register` et `Summary` : implémentation de la machine à états de proposition pour un créneau et de l'enregistreur de résumés d'intervalle.
- `Slot`, `Step`, `ValueKey`, `Proposal` et `PriorityRng` : créneau de journal, numéro d'étape logique, identifiant global de valeur, proposition classée par priorité et générateur de nombres aléatoires déterministe.
- `ConsensusErr` et `ConsensusResult` : définitions d'erreurs couvrant la validation de configuration, l'ensemble des membres, la limite de charge utile, les instantanés périmés et la compression non validée.

## Dépendances

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
