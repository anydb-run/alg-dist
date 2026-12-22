# quepaxa_io

Inneall comhthoilse aon-bhabhta QuePaxa do ghrúpa finnéithe gan tiomáint IO.

Díthcheanglaíonn ionchur imeachtaí agus aschur gníomhartha an tsraith líonra agus stórála; tiomnaíonn an príomhnód tosaíochta sliotar i gceann babhta amháin nuair nach bhfuil aon choinbhleacht ann; filleann sé go huathoibríoch ar chomhthionól il-bhabhta le tosaíocht randamach nuair a bhíonn iomaíocht nód nó athshlánú deighilte ann; agus tacaíonn sé le teacht suas trí bhuille croí agus le suiteáil seatmhí comhbhrúite.

## Sampla úsáide

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Tosaigh meaisín staid mhacasamhla do gach nód den ghrúpa finnéithe.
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

  // Tiomnaíonn an príomhnód tosaíochta dhá ordú as a chéile ar an gcosán tapa aon-bhabhta.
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

  // Gin seatmh comhbhrúite de na sliotair thiomanta agus glan an loga stairiúil.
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

## Cur síos ar an gcomhéadan

- `Replica`: meaisín stáit macasamhail ghrúpa finné gan IO, a phróiseálann `Input` trí `step` agus a thugann liosta `Action` ar ais, agus a ghearann sliotáin atá tiomnaithe trí `compact_through`.
- `ConsensusCfg` agus `Snapshot`: paraiméadair chumraíochta an ghrúpa finné agus struchtúr cur síos ar `Snapshot` chun nóid atá ar gcúl a thabhairt suas chun dáta.
- `Input` agus `Action`: imeachtaí ionchuir sheachtraigh (clúdach líonra, tic cloig loighciúil, tairiscint áitiúil, suiteáil `Snapshot`) agus fo-iarmhairtí ar feitheamh (pacáiste a sheoladh, tiomnú in ord, `Snapshot` a iarraidh).
- `Envelope` agus `Msg`: teachtaireachtaí iarrtais taifeadta, freagra taifeadta, fógairt chinnidh, teacht suas chun dáta agus buille croí a mhalartaítear idir nóid.
- `SlotProposer`, `Register` agus `Summary`: meaisín stáit tairisceana aon sliotáin agus cur i bhfeidhm taifeadóra achoimre eatraimh.
- `Slot`, `Step`, `ValueKey`, `Proposal` agus `PriorityRng`: sliotán loga, uimhir chéim loighciúil, aitheantóir luacha domhanda, tairiscintí sórtáilte de réir tosaíochta agus gineadóir uimhreacha randamacha cinntitheach.
- `ConsensusErr` agus `ConsensusResult`: sainmhínithe earráidí mar bhailíochtú cumraíochta, tacar comhaltaí, teorainn phálasta, `Snapshot` imithe in éag agus comhdhlúthú neamhthiomnaithe.

## Spleáchais

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
