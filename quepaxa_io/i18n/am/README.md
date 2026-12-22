# quepaxa_io

የIO ድራይቭር የሌለው የQuePaxa የምስክር ጉባኤ አንድ-ዙር የግንዛቤ ኢንጂን።

በክስተት ግብዓትና በእርምጃ ውጤት አማካይነት የአውታረ መረብንና የማከማቻ ንብርብሩን ይነጣጠላል። የመረጠው ዋና ኖድ ምንም ግጭት በሌለበት ጊዜ በአንድ ዙር ስሎትን ያስገባል፤ ኖዶች ሲወዳደሩ ወይም የክፍፍል መልሶ ምጣት ሲከሰት ግን በራሱ ወደ ብዙ-ዙር በዘፈቀደ የቅድሚያ ውይይት ይመለሳል። እንዲሁም የልብ ምት መከተልንና የስካንሾት ማጠቃለያን ማስገጠምን ይደግፋል።

## የአጠቃቀም ምሳሌ

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // ለምስክር ጉባኤው ኖዶች የቅጂ ሁኔታ ማሽኖችን ይጀምሩ።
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

  // የመረጠው ዋና ኖድ በአንድ-ዙር ፈጣን መንገድ ሁለት ትእዛዞችን በተከታታይ ያስገባል።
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

  // ለተሰጡት ስሎቶች የተጠቃለለ ስካንሾት ይፍጠርና የታለፈውን መዝገብ ያጽዳ።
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

## የመገጣጠሚያ ማብራሪያ

- `Replica`፦ የIO ድራይቭር የሌለው የምስክር ጉባኤ የቅጂ ሁኔታ ማሽን፤ በ`step` አማካይነት `Input`ን ይቀብላልና የ`Action` ዝርዝርን ይመልሳል፣ በ`compact_through` አማካይነትም የተሰጡትን ስሎቶች ይቁርጣል።
- `ConsensusCfg` እና `Snapshot`፦ የምስክር ጉባኤ የአደራደር መለኪያዎች እና ወደኋላ የቀሩ ኖዶችን ለማካካስ የሚያገለግሉ የስካንሾት መግለጫ መዋቅሮች።
- `Input` እና `Action`፦ ከውጭ የሚመጡ ክስተቶች (የኔትወርክ ማሸጊያዎች፣ የአመክንዮ ሰዓት ጠብታዎች፣ የአካል ሐሳቦች፣ የስካንሾት ማስገጠሚያዎች) እና ለመፈጸም የሚጠበቁ ተጨማሪ ውጤቶች (መልእክት ማስተላለፍ፣ በቅደም ተከተል ማስገባት፣ ስካንሾት መጠየቅ)።
- `Envelope` እና `Msg`፦ ኖዶች በመካከል የሚለዋወጧቸው የመዝገብ ጥያቄዎች፣ የመዝገብ ምላሾች፣ የውሳኔ ማሳወቂያዎች፣ የማካካሻና የልብ ምት መልእክቶች።
- `SlotProposer`፣ `Register` እና `Summary`፦ የአንድ ስሎት ሐሳብ ሁኔታ ማሽን እና የጊዜ ክልል ማጠቃለያ መዝገብ አተ
- `Slot`፣ `Step`፣ `ValueKey`፣ `Proposal` እና `PriorityRng`፦ የሎግ ስሎት፣ የሎጂክ ደረጃ ቁጥር፣ የግሎባል እሴት መለያ፣ በቅድሚያ የሚመደቡ ሐሳቦች እና ወሳኝ የዘፈቀደ ቁጥር ማመንጫ።
- `ConsensusErr` እና `ConsensusResult`፦ የቅንብር ማረጋገጫ፣ የአባላት ስብስብ፣ የጭነት ከፍተኛ ወሰን፣ የጠፋ ስካን እና ያልተፈረመ ማጠቃለያ ወዘተ የስህተት ትርጓሜዎች።

## ጥገኝነቶች

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
