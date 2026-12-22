# quepaxa_io

Motora konsensûsê ya yek-dorî ya koma şahidiyê ya QuePaxa ya bêyî ajokarên IO.

Bi têketina bûyeran û derketina çalakiyan qata torê û depokirinê ji hev cuda dike; girêka sereke ya bijarte, dema ku nakokî tune be, di yek dorê de slotan radiguhezîne; dema ku girêk pêşbaziyê bikin an parçebûn vegere, bi xweber vedigere li hevhatina pir-dorî ya bi pêşengiya tesadufî, û piştgirî dide şopandina lêdana dil û sazkirina wêneya bingehîn a kompreskirî.

## Mînakên bikaranînê

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Ji bo her girêka koma şahidiyê makîneya rewşê ya replîkayê destpêk bike.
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

  // Girêka sereke ya bijarte bi rêya rêya bilez a yek-dorî du fermanan li pey hev radiguhezîne.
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

  // Wêneyeke bingehîn a kompreskirî ya slotên radigehandî çêke û logên dîrokî paqij bike.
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

## Şiroveya navgînan

- `Replica`: Makîneya rewşê ya replîkayê ya koma şahidiyê ya bêyî IO; bi `step` bûyerên `Input` pêvajoyê dike û lîsteya `Action` vedigerîne, bi `compact_through` jî slotên radigehandî kurt dike.
- `ConsensusCfg` û `Snapshot`: Parametreyên mîhengkirina koma şahidiyê û avahiya danasîna wêneya bingehîn ji bo şopandina girêkên paşmayî.
- `Input` û `Action`: Bûyerên têketina derve (pakkirina torê, tikandina saeta mentiqî, pêşniyara herêmî, sazkirina wêneya bingehîn) û bandorên alî yên ku divê bêne pêkanîn (şandina pakêtan, radigehandina bi rêz, daxwaza wêneya bingehîn).
- `Envelope` û `Msg`: Peyamên ku di navbera girêkan de tên guhertin: daxwazên tomarkirinê, bersivên tomarkirinê, agahdariyên biryarê, şopandin û peyamên lêdana dil.
- `SlotProposer`, `Register` û `Summary`: Pêkanîna makîneya rewşê ya pêşniyara yek-slotî û tomarê kurtasîyên navberan.
- `Slot`, `Step`, `ValueKey`, `Proposal` û `PriorityRng`: Slotên rojnameyê, hejmarên gavên mentiqî, nîşanderên nirxê yên gerdûnî, pêşniyarên li gorî pêşengiyê rêzkirî û çêkerê hejmarên tesadufî yên diyarker.
- `ConsensusErr` û `ConsensusResult`: Pênaseyên xeletiyan ên wekî kontrolkirina mîhengê, koma endaman, sînorê barê, wêneya bingehîn a kevnbûyî û kompresyona nehatî radigehandin.

## Girêdayîbûn

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
