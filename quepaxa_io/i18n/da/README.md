# quepaxa_io

IO-fri konsensusmotor til enkelt-rund-afsluttelse for QuePaxa-vittnesgrupper.

Adskiller netværks- og lagringslag via eventinput og aktionsoutput. Den foretrukne primærnode afslutter slots i én runde ved fravær af konflikter; ved nodekonkurrence eller partitiongenopretning falder den automatisk tilbage til konvergens i flere runder med tilfældig prioritet. Understøtter indhentning via hjerteslag og installation af komprimerede snapshots.

## Brugseksempel

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Initialiser replikstatmaskinen for hver node i vittnesgruppen.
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

  // Den foretrukne primærnode sender to kommandoer efter hinanden via den hurtige enkelt-rundesti.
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

  // Generer et komprimeret snapshot over de afsluttede slots og rydder den historiske log.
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

## Grænsefladebeskrivelse

- `Replica`: IO-fri replikstatmaskine for vittnesgrupper. Behandler `Input` via `step` og returnerer en liste over `Action`. Afkorter afsluttede slots via `compact_through`.
- `ConsensusCfg` og `Snapshot`: Konfigurationsparametre for vittnesgrupper samt en struktur til at beskrive snapshots til indhentning for bagudstående noder.
- `Input` og `Action`: Eksterne inputevents (netværksenvelopper, logiske klokkeslag, lokale forslag, snapshotinstallation) samt sideeffekter, der skal udføres (meddelelsessending, sekventiel afsluttelse, snapshotanmodning).
- `Envelope` og `Msg`: Meddelelser, der udveksles mellem noder – registreringsanmodninger, registreringsbekræftelser, beslutningsnotifikationer, indhentnings- og hjerteslagsmeddelelser.
- `SlotProposer`, `Register` og `Summary`: Implementeringer af en statmaskine til forslag om enkelte slots samt en registreringsenhed til intervaloversigter.
- `Slot`, `Step`, `ValueKey`, `Proposal` og `PriorityRng`: Logslots, logiske trinnumre, globale værdiidentifikatorer, prioritetsordnede forslag samt en deterministisk tilfældighedstalsgenerator.
- `ConsensusErr` og `ConsensusResult`: Fejldefinitioner vedrørende konfigurationsvalidering, medlemssamlinger, belastningsgrænser, forældede snapshots og ukomprimeret afsluttelse.

## Afhængigheder

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
