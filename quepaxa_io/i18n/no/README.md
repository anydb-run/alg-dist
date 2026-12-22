# quepaxa_io

En en-rundskonsensusmotor for vitnegrupper i QuePaxa uten IO-drivere.

Kober nettverks- og lagringslagene fra hverandre ved hjelp av hendelsesinndata og handlingsutdata. Den foretrukne primærnoden sender en slot på én runde når det ikke er konflikter. Ved konkurranse mellom noder eller gjenoppretting etter en partisjon faller den automatisk tilbake til konvergens over flere runder med tilfeldig prioritet. Støtter også innhenting via hjerteslag og installasjon av komprimerte øyeblikksbilder.

## Bruksempel

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Initialiserer replikastatmaskiner for hver node i vitnegruppen.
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

  // Den foretrukne primærnoden sender to kommandoer på rad via den raske veien for én runde.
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

  // Genererer et komprimert øyeblikksbilde av de sendte slotene og rydder opp i historiske logger.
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

## Grensesnittbeskrivelse

- `Replica`: En replikastatmaskin for vitnegrupper uten IO. Behandler `Input` gjennom `step` og returnerer en liste med `Action`, og trunkerer sendte sloter gjennom `compact_through`.
- `ConsensusCfg` og `Snapshot`: Konfigurasjonsparametere for vitnegruppen samt en struktur som beskriver øyeblikksbilder for innhenting av etterstående noder.
- `Input` og `Action`: Eksterne inndatahendelser (nettverkskonvolutter, logiske klokkeslag, lokale forslag og installasjon av øyeblikksbilder) samt sidevirkninger som skal utføres (sending av pakker, sekvensiell sending og forespørsler om øyeblikksbilder).
- `Envelope` og `Msg`: Meldinger som utveksles mellom noder, inkludert registreringsforespørsler, registreringssvar, vedtaksvarsler, innhentingsmeldinger og hjerteslag.
- `SlotProposer`, `Register` og `Summary`: Implementasjon av en statmaskin for forslag til én slot samt en logger for intervallsummer.
- `Slot`, `Step`, `ValueKey`, `Proposal` og `PriorityRng`: Logesloter, logiske trinnnummer, globale verdienheter, prioritetsordnede forslag og en deterministisk generator for tilfeldige tall.
- `ConsensusErr` og `ConsensusResult`: Feildefinisjoner for konfigurasjonskontroll, medlemsmengder, belastningstak, utgåtte øyeblikksbilder og ukomprimerte data som ikke er sendt.

## Avhengigheter

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
