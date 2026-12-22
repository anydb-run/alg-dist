# quepaxa_io

IO డ్రైవర్ లేని QuePaxa సాక్షి సమూహం యొక్క ఒకే-రౌండ్ సంహితా ఇంజిన్.

ఈవెంట్ ఇన్‌పుట్‌లు మరియు చర్యల అవుట్‌పుట్ ద్వారా నెట్‌వర్క్, స్టోరేజ్ పొరలను వేరుచేస్తుంది; కాన్ఫ్లిక్టు లేని సందర్భాల్లో ముందస్తు ప్రధాన నోడ్ ఒకే రౌండ్‌లో స్లాట్‌ను సమర్పిస్తుంది; నోడ్ పోటీ లేదా పార్టిషన్ పునరుద్ధరణ సమయంలో స్వయంచాలకంగా బహుళ-రౌండ్ యాదృచ్ఛిక ప్రాధాన్యత అభిసరణకు తిరిగి వెళ్లి, హార్ట్‌బీట్ తిరుగుదల మరియు స్నాప్‌షాట్ కంప్రెషన్ ఇన్‌స్టాలేషన్‌ను కూడా మద్దతు ఇస్తుంది.

## ఉపయోగ ఉదాహరణ

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // సాక్షి సమూహంలోని ప్రతి నోడ్ కోసం రెప్లికా స్టేట్ మెషిన్‌ను ప్రారంభించండి.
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

  // ముందస్తు ప్రధాన నోడ్ ఒకే-రౌండ్ వేగవంతమైన మార్గం ద్వారా వరుసగా రెండు కమాండ్‌లను సమర్పిస్తుంది.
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

  // సమర్పించబడిన స్లాట్‌ల కంప్రెస్డ్ స్నాప్‌షాట్‌ను సృష్టించి, చారిత్రక లాగ్‌లను తొలగించండి.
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

## ఇంటర్‌ఫేస్ వివరణ

- `Replica`: IO లేని సాక్షి సమూహ రెప్లికా స్టేట్ మెషిన్; `step` ద్వారా `Input`ను ప్రాసెస్ చేసి `Action` జాబితాను తిరిగి ఇస్తుంది, `compact_through` ద్వారా సమర్పించబడిన స్లాట్‌లను కత్తిరిస్తుంది.
- `ConsensusCfg` మరియు `Snapshot`: సాక్షి సమూహ కాన్ఫిగరేషన్ పరామితులు, అలాగే వెనుకబడిన నోడ్‌ల తిరుగుదలకు ఉపయోగించే స్నాప్‌షాట్ వివరణా నిర్మాణం.
- `Input` మరియు `Action`: బాహ్య ఇన్‌పుట్ ఈవెంట్‌లు (నెట్‌వర్క్ ఎన్వలప్‌లు, లాజికల్ క్లాక్ టిక్‌లు, స్థానిక ప్రతిపాదనలు, స్నాప్‌షాట్ ఇన్‌స్టాలేషన్‌లు) మరియు నిర్వహించాల్సిన పార్శ్వ ప్రభావాలు (సందేశాల పంపిణీ, క్రమబద్ధమైన సమర్పణ, స్నాప్‌షాట్ అభ్యర్థనలు).
- `Envelope` మరియు `Msg`: నోడ్‌ల మధ్య మార్పిడి చేసే నమోదు అభ్యర్థనలు, నమోదు స్పందనలు, నిర్ణయ సూచనలు, తిరుగుదల మరియు హార్ట్‌బీట్ సందేశాలు.
- `SlotProposer`, `Register` మరియు `Summary`: ఒకే స్లాట్ ప్రతిపాదన స్టేట్ మెషిన్ మరియు అంతరావధి సారాంశ రికార్డర్ అమలు.
- `Slot`, `Step`, `ValueKey`, `Proposal` మరియు `PriorityRng`: లాగ్ స్లాట్‌లు, లాజికల్ స్టెప్ సంఖ్యలు, ప్రపంచవ్యాప్త విలువ గుర్తింపులు, ప్రాధాన్యత ప్రకారం క్రమబద్ధీకరించిన ప్రతిపాదనలు మరియు నిర్ణయాత్మక యాదృచ్ఛిక సంఖ్య జనకం.
- `ConsensusErr` మరియు `ConsensusResult`: కాన్ఫిగరేషన్ ధృవీకరణ, సభ్యుల సమితి, లోడ్ పరిమితి, గడువు ముగిసిన స్నాప్‌షాట్‌లు, సమర్పించని కంప్రెషన్ వంటి తప్పుల నిర్వచనాలు.

## ఆధారాలు

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
