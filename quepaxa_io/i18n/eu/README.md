# quepaxa_io

IO driverrik gabeko QuePaxa lekukotzaile-taldeko erlobo bakarreko adostasun-motorra.

Gertaeren bidezko sarrerek eta ekintzen bidezko irteerek sare- eta biltegiratze-geruzak elkarrengandik bereizten dituzte; lehentasunezko nagusiak, gatazkarik ez dagoenean, zirrikitu bat erlobo bakarrean konprometitzen du; nodoen lehia edo partizioa berreskuratzean, automatikoki itzultzen da erlobo anitzeko ausazko lehentasun-konbergentziara, eta bihotz-taupaden bidezko harrapaketa eta irudi-argazkien konpresioaren bidezko instalazioa ere babesten ditu.

## Erabilera-adibidea

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Hasieratu lekukotzaile-taldeko nodo bakoitzaren erreplika-egoera-makina.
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

  // Lehentasunezko nagusiak bi komando jarraian konprometitzen ditu erlobo bakarreko bide azkarraren bidez.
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

  // Sortu konprometitutako zirrikituen irudi-argazki konprimatua eta garbitu historikoaren egunkaria.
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

## Interfazearen deskribapena

- `Replica`: IO driverrik gabeko lekukotzaile-taldeko erreplika-egoera-makina; `step` bidez `Input` prozesatzen du eta `Action` zerrenda bat itzultzen du, eta `compact_through` bidez konprometitutako zirrikituak moztu.
- `ConsensusCfg` eta `Snapshot`: lekukotzaile-taldearen konfigurazio-parametroak eta atzeratutako nodoen harrapaketarako erabiltzen diren irudi-argazkien deskribapen-egiturak.
- `Input` eta `Action`: kanpoko sarrerako gertaerak (sareko envelopak, logika-erloboaren taupadak, tokiko proposamenak, irudi-argazkien instalazioak) eta exekutatu beharreko ondorioak (mezuak bidaltzea, ordenan konprometitzea, irudi-argazkiak eskatzea).
- `Envelope` eta `Msg`: nodoen artean trukatzen diren eskaera-erregistroen, erantzun-erregistroen, erabaki-ohartarazpenen, harrapaketaren eta bihotz-taupadaren mezuak.
- `SlotProposer`, `Register` eta `Summary`: zirrikitu bakarreko proposamen-egoera-makinaren eta tarteen laburpen-erregistroaren inplementazioa.
- `Slot`, `Step`, `ValueKey`, `Proposal` eta `PriorityRng`: egunkari-zirrikituak, urrats logikoen zenbakiak, balio globalen identifikatzaileak, lehentasunaren arabera ordenatutako proposamenak eta eragiketa deterministako ausazko zenbaki-sorgailua.
- `ConsensusErr` eta `ConsensusResult`: konfigurazio-egiaztapeneko, kideen multzoko, karga-mugako, irudi-argazki zaharkituetako eta konprimatu gabeko konpromisoetako akatsen definizioak.

## Mendekotasunak

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
