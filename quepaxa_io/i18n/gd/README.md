# quepaxa_io

Einnsean co-aonta aon-chuairt buidhne fianais QuePaxa gun draibhear IO.

Tha e a' dealachadh an t-sreath lìonaidh agus an t-sreath stòraidh tro chur-a-steach thachartasan agus toradh ghnìomhan; bidh am prìomh nód as fheàrr leinn a' cur a-steach slot ann an aon chuairt nuair nach eil còmhstri ann, agus nuair a bhios farpais nód no ath-shlànachadh sgaradh ann, tillear gu fèin-ghluasadach gu co-aonta ioma-chuairt le prìomhachas air thuaiream, agus bheir e taic do bhuail cridhe a' glacadh suas agus do stàladh dhlùthadh dhealbh-ghoirid.

## Eisimpleir cleachdaidh

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Tòisich inneal stàite mac-samhail airson gach nód sa bhuidheann fianuis.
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

  // Bidh am prìomh nód rogha a' coileanadh dà àithne an dèidh a chèile tron t-slighe luath aon-chuairt.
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

  // Dèan dealbh-teann dùmhlaichte de na sliotan a chaidh a ghealltainn agus glan na logaichean eachdraidh.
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

## Tuairisgeul air an eadar-aghaidh

- `Replica`: inneal-stàite replica a' bhuidheann fianais gun IO, a' làimhseachadh `Input` tro `step` agus a' tilleadh liosta `Action`, agus a' gearradh sliotan coileanta tro `compact_through`.
- `ConsensusCfg` agus `Snapshot`: paramadairean rèiteachaidh a' bhuidheann fianais agus structar tuairisgeul snapshot airson nodaichean a tha air dheireadh a ghlacadh suas.
- `Input` agus `Action`: tachartasan cuir a-steach bhon taobh a-muigh (cèisean lìonra, gleoc loidsigeach a' bualadh, moladh ionadail, stàladh snapshot) agus fo-bhuaidhean ri an coileanadh (cur a-mach pacaidean, cur a-steach ann an òrdugh, iarraidh snapshot).
- `Envelope` agus `Msg`: iarrtasan clàraidh, freagairtean clàraidh, brathan co-dhùnaidh, teachdaireachdan glacaidh-suas agus bualadh-cridhe air an iomlaid eadar nodaichean.
- `SlotProposer`, `Register` agus `Summary`: inneal-stàite moladh aon-slot agus buileachadh clàraiche geàrr-chunntas raoin.
- `Slot`, `Step`, `ValueKey`, `Proposal` agus `PriorityRng`: sliotan loga, àireamh ceum loidsigeach, aithnichear luach cruinneil, molaidhean air an òrdachadh a rèir prìomhachais agus gineadair àireamhan air thuaiream cinnteach.
- `ConsensusErr` agus `ConsensusResult`: mìneachaidhean mearachd airson dearbhadh rèiteachaidh, seata bhall, crìoch ualaidh, snapshot a tha air ùine a dhol thairis, agus teannachadh nach deach a chur a-steach.

## Eisimeileachd

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
