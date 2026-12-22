# quepaxa_io

Einrundesamtykkemotor for QuePaxa-vitnegrupper, utan IO-drivar.

Gjennom inndata av hendingar og utdata av handlingar koplar han frå nettverks- og lagringslaget. Den føretrekte hovudnoden setjer slot i éin runde når det ikkje er konfliktar; ved konkurranse mellom nodar eller gjenoppretting etter ein deling fell han automatisk tilbake til fleir-rundes konvergens med tilfeldig prioritet. Støttar òg innhenting av hjartetaks og installasjon av komprimerte øyeblikksbilete.

## Bruksdøme

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Initialiser replikastatmaskina for kvar node i vitnegruppa.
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

  // Den føretrekte hovudnoden setjer to kommandoar på rad via den raske einrundesvegen.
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

  // Lag eit komprimert øyeblikksbilete av dei sette slota og rydd i historiske loggar.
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

## Grensesnittskildring

- `Replica`: Replikastatmaskina for vitnegrupper utan IO. Handsamar `Input` via `step` og returnerer ei `Action`-liste; trunkerer sette slot via `compact_through`.
- `ConsensusCfg` og `Snapshot`: Konfigurasjonsparametrar for vitnegrupper og strukturen som skildrar øyeblikksbilete for innhenting av etterslepande nodar.
- `Input` og `Action`: Ytre hendingar (nettverkskonvoluttar, logiske klokkeslag, lokale forslag, installasjon av øyeblikksbilete) og verknader som skal utførast (sende pakkar, setje inn i rekkjefølgje, be om øyeblikksbilete).
- `Envelope` og `Msg`: Meldingar som utvekslast mellom nodar: registreringsforespurnader, registreringssvar, vedtaksmeldingar, innhentingsmeldingar og hjartetaks.
- `SlotProposer`, `Register` og `Summary`: Implementasjonar av statmaskina for forslag om éin slot og registret for samandrag over intervall.
- `Slot`, `Step`, `ValueKey`, `Proposal` og `PriorityRng`: Logslot, logiske
- `ConsensusErr` og `ConsensusResult`: feildefinisjonar for konfigurasjonsvalidering, medlemsamling, lasttak, utgått øyeblikksbilete og ikkje innsende komprimering.

## Avhengnader

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
