# quepaxa_io

QuePaxa-vittnesgrupps konsensusmotor för en enda runda utan IO-drivare.

Genom att frikoppla nätverks- och lagringslagren via händelseindata och åtgärdsutdata skickar den föredragna primärnoden en slot i en enda runda när det inte finns några konflikter. Vid nodkonkurrens eller återställning efter partitioner återgår den automatiskt till flera rundor med slumpmässig prioriteringskonvergens, och den stöder även ikappkörning via hjärtslag samt installation av komprimerade ögonblicksbilder.

## Användningsexempel

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Initiera replikmaskintillstånd för varje nod i vittnesgruppen.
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

  // Den föredragna primärnoden skickar kontinuerligt två kommandon via den snabba envägsstigen.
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

  // Skapa en komprimerad ögonblicksbild av de skickade slotten och rensa historisk logg.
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

## Gränssnittsbeskrivning

- `Replica`: En replikmaskin för vittnesgruppen utan IO, som bearbetar `Input` via `step` och returnerar en lista med `Action`, samt trunkerar skickade slott via `compact_through`.
- `ConsensusCfg` och `Snapshot`: Konfigurationsparametrar för vittnesgruppen samt en struktur för ögonblicksbildsbeskrivning som används för ikappkörning av eftersläpande noder.
- `Input` och `Action`: Externa händelseindata (nätverkskuvert, logiska klocktickingar, lokala förslag, installation av ögonblicksbilder) samt exekverbara sidoeffekter (skicka paket, skicka i ordning, begära ögonblicksbilder).
- `Envelope` och `Msg`: Meddelanden som utbyts mellan noder, inklusive registreringsförfrågningar, registreringsbekräftelser, beslutsmeddelanden, ikappkörningsmeddelanden och hjärtslagsmeddelanden.
- `SlotProposer`, `Register` och `Summary`: Implementering av en maskin för förslag av enskilda slott samt en loggare för intervallsammanfattningar.
- `Slot`, `Step`, `ValueKey`, `Proposal` och `PriorityRng`: Loggslots, logiska stegnummer, globala värdeidentifierare, prioriteringsordnade förslag samt en deterministisk slumpgenererare.
- `ConsensusErr` och `ConsensusResult`: Feldefinitioner för konfigurationsvalidering, medlemsmängd, belastningstak, föråldrade ögonblicksbilder samt okomprimerade data som ännu inte skickats.

## Beroenden

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
