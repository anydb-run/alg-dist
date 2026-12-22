# quepaxa_io

QuePaxa liecību grupas viena raunda konsensa mehānisms bez IO draivera.

Izmantojot notikumu ievadi un darbību izvadi, tas atdala tīkla un glabāšanas slāņus; izvēles galvenais mezgls bez konfliktiem viena raunda laikā nosūta slota komandas, bet mezglu konkurences vai nodalījuma atjaunošanas gadījumā automātiski pāriet uz vairāku raundu konverģenci ar nejaušu prioritāšu secību, turklāt atbalsta sirdspukstu atgūšanu un momentuzņēmumu saspiešanas instalēšanu.

## Lietošanas piemērs

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Inicializē liecību grupas katram mezglam replikas stāvokļa mašīnu.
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

  // Izvēles galvenais mezgls ar viena raunda ātro ceļu secīgi nosūta divas komandas.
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

  // Izveido saspiestu momentuzņēmumu par nosūtītajiem slotiem un notīra vēsturiskos žurnālus.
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

## Saskarnes apraksts

- `Replica`: liecību grupas replikas stāvokļa mašīna bez IO; ar `step` apstrādā `Input` un atgriež `Action` sarakstu, bet ar `compact_through` apgriež nosūtītos slotus.
- `ConsensusCfg` un `Snapshot`: liecību grupas konfigurācijas parametri un momentuzņēmuma apraksta struktūra, ko izmanto atpalikušu mezglu atgūšanai.
- `Input` un `Action`: ārējie ieejas notikumi (tīkla aploksnes, loģiskā pulksteņa signāli, lokāli priekšlikumi un momentuzņēmumu instalēšana) un izpildāmās blakusdarbības (paziņojumu sūtīšana, secīga nosūtīšana un momentuzņēmuma pieprasīšana).
- `Envelope` un `Msg`: starp mezgliem apmaināmie reģistra pieprasījumi, atbildes par reģistriem, lēmumu paziņojumi, atgūšanas un sirdspukstu ziņas.
- `SlotProposer`, `Register` un `Summary`: viena slota priekšlikumu stāvokļa mašīnas un intervālu kopsavilkumu reģistratora implementācija.
- `Slot`, `Step`, `ValueKey`, `Proposal` un `PriorityRng`: žurnāla slots, loģiskā soļa numurs, globālās vērtības identifikators, pēc prioritātes sakārtoti priekšlikumi un deterministisks nejaušu skaitļu ģenerators.
- `ConsensusErr` un `ConsensusResult`: kļūdu definīcijas konfigurācijas validācijai, dalībnieku kopai, slodzes ierobežojumam, novecojušiem momentuzņēmumiem un nenosūtītai saspiešanai.

## Atkarības

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
