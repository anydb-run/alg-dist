# quepaxa_io

IO-aandrywerlose QuePaxa-getuiegroep-eenronde-konsensusenjin.

Deur gebeurtenisinvoer en aksie-uitset te ontkoppel, skei dit die netwerk- en bergingslae; die voorkeurhoofnodus stuur 'n gleuf in een ronde vas wanneer daar geen botsing is nie, val outomaties terug na meerder rondes van ewekansige prioriteitskonvergensie wanneer nodusse meeding of 'n partisie herstel word, en ondersteun hartklop-inhaal en installasie van saamgeperste momentopnames.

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

  // Initialiseer die replika-toestandsmasjien vir elke nodus in die getuiegroep.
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

  // Die voorkeurhoofnodus stuur twee opdragte opeenvolgend via die vinnige eenrondepad vas.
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

  // Genereer 'n saamgeperste momentopname van die vasgestuurde gleuf en maak historiese logboeke skoon.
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

## Koppelvlakbeskrywing

- `Replica`: 'n IO-aandrywerlose getuiegroep-replika-toestandsmasjien wat `Input` deur `step` verwerk en 'n lys `Action` teruggee, en reeds vasgestuurde gleuwe deur `compact_through` afkap.
- `ConsensusCfg` en `Snapshot`: getuiegroep-konfigurasieparameters en 'n momentopname-beskrywingsstruktuur wat gebruik word vir die inhaal van agtergeblewe nodusse.
- `Input` en `Action`: eksterne invoergebeurtenisse (netwerkomhulsels, logiese klok-tikke, plaaslike voorstelle, momentopname-installasie) en bywerkinge wat uitgevoer moet word (pakketversending, vasstelling in volgorde, versoek om momentopname).
- `Envelope` en `Msg`: rekordversoeke, rekordantwoorde, besluitkennisgewings, inhaal- en hartklopboodskappe wat tussen nodusse uitgeruil word.
- `SlotProposer`, `Register` en `Summary`: implementering van 'n toestandsmasjien vir enkelgleufvoorstelle en 'n intervalopsommingrekorder.
- `Slot`, `Step`, `ValueKey`, `Proposal` en `PriorityRng`: loggleuf, logiese stapnommer, globale waarde-identifiseerder, voorstelle gerangskik volgens prioriteit en 'n deterministiese ewekansigegetalgenerator.
- `ConsensusErr` en `ConsensusResult`: foutdefinisies vir konfigurasievalidasie, ledeversameling, maksimumlastlimiet, verouderde momentopnames en saamgepersde data wat nie vasgestuur is nie.

## Afhanklikhede

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
