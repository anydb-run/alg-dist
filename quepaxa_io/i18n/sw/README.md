# quepaxa_io

Injini ya makubaliano ya raundi moja ya kundi la mashahidi la QuePaxa isiyoendeshwa na IO.

Hutenganisha tabaka la mtandao na tabaka la uhifadhi kupitia ingizo la matukio na toleo la matendo; nodi ya kwanza inayopendelewa huwasilisha nafasi katika raundi moja wakati hakuna mgongano, wakati wa ushindani wa nodi au kurejeshwa la mgawanyiko hurudi kiotomatiki kwa kukamilika kwa vipimo vya nasibu vya raundi nyingi, huku ikisaidia kufuatilia kupitia mapigo ya moyo na kusakinisha picha ya mkato iliyobanwa.

## Mfano wa matumizi

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Ianzishe mashine ya hali ya nakala kwa kila nodi ya kundi la mashahidi.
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

  // Nodi ya kwanza inayopendelewa huwasilisha amri mbili mfululizo kupitia njia ya haraka ya raundi moja.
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

  // Zalisha picha ya mkato iliyobanwa ya nafasi zilizowasilishwa na uondoe rekodi za zamani.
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

## Maelezo ya kiolesura

- `Replica`：mashine ya hali ya nakala ya kundi la mashahidi lisilo na IO, inachakata `Input` kupitia `step` na kurudisha orodha ya `Action`, na kufuta nafasi zilizowasilishwa kupitia `compact_through`.
- `ConsensusCfg` na `Snapshot`：vigezo vya usanifu wa kundi la mashahidi na muundo wa maelezo ya picha ya mkato unaotumiwa na nodi zilizosalia nyuma kufuatilia.
- `Input` na `Action`：matukio ya nje ya ingizo (kofia za mtandao, mapigo ya saa ya kimantiki, mapendekezo ya ndani, na kusakinisha picha ya mkato) pamoja na athari zinazotarajiwa kutekelezwa (kutuma pakiti, kuwasilisha kwa mpangilio, na kuomba picha ya mkato).
- `Envelope` na `Msg`：ujumbe unaobadilishwa kati ya nodi, ikiwa ni maombi ya rekodi, majibu ya rekodi, taarifa za maamuzi, kufuatilia, na mapigo ya moyo.
- `SlotProposer`, `Register` na `Summary`：utekelezaji wa mashine ya hali ya pendekezo la nafasi moja na rekodi ya muhtasari wa kipindi.
- `Slot`, `Step`, `ValueKey`, `Proposal` na `PriorityRng`：nafasi za rekodi, nambari za hatua za kimantiki, vitambulisho vya thamani vya jumla, mapendekezo yaliyopangwa kwa kipaumbele, na jenereta ya nambari nasibu yenye uthabiti.
- `ConsensusErr` na `ConsensusResult`：ufafanuzi wa makosa yanayohusisha ukaguzi wa usanifu, mkusanyiko wa wanachama, kikomo cha mzigo, picha za mkato zilizopita muda, na kufungwa kwa ubanishaji usiowasilishwa.

## Utegemezi

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
