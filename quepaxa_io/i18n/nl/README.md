# quepaxa_io

QuePaxa-consensusengine voor getuigenisgroepen met een enkele ronde, zonder IO-driver.

De netwerk- en opslaglaag worden ontkoppeld via gebeurtenisinput en actie-output. De voorkeursmaster commit in één ronde een slot bij afwezigheid van conflicten; bij concurrentie tussen nodes of herstel na een partitie valt de engine automatisch terug op meerderheidsconvergentie met willekeurige prioriteit over meerdere rondes. Ook worden heartbeat-inhaalacties en installatie van gecomprimeerde snapshots ondersteund.

## Gebruiksvoorbeeld

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Initialiseer de replicatietoestandsmachine voor elke node in de getuigenisgroep.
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

  // De voorkeursmaster committ opeenvolgend twee commando's via het snelle pad van een enkele ronde.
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

  // Genereer een gecomprimeerde snapshot van de gecommitteerde slots en ruim de historische logboeken op.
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

## Interfacebeschrijving

- `Replica`: replicatietoestandsmachine voor een getuigenisgroep zonder IO; verwerkt `Input` via `step` en geeft een lijst met `Action` terug; knipt gecommitteerde slots af via `compact_through`.
- `ConsensusCfg` en `Snapshot`: configuratieparameters voor de getuigenisgroep en een structuur voor snapshotbeschrijvingen waarmee achtergebleven nodes kunnen inhaken.
- `Input` en `Action`: externe inputgebeurtenissen (netwerkenveloppen, logische kloktikken, lokale voorstellen, snapshotinstallatie) en uit te voeren neveneffecten (pakketten verzenden, sequentieel committen, snapshots aanvragen).
- `Envelope` en `Msg`: berichten die tussen nodes worden uitgewisseld, waaronder recordopvragingen, recordantwoorden, besluitmeldingen, inhaalberichten en heartbeats.
- `SlotProposer`, `Register` en `Summary`: implementatie van een toestandsmachine voor het voorstellen van een enkele slot en een recorder voor intervaloverzichten.
- `Slot`, `Step`, `ValueKey`, `Proposal` en `PriorityRng`: logslots, logische stapnummers, globale waarde-identificatoren, op prioriteit gesorteerde voorstellen en een deterministische willekeurige-getallengenerator.
- `ConsensusErr` en `ConsensusResult`: foutdefinities voor configuratievalidatie, lidmaatschapsgroepen, payloadlimieten, verlopen snapshots en niet-gecommitteerde compressie.

## Afhankelijkheden

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
