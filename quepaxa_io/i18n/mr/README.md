# quepaxa_io

IO-मुक्त QuePaxa साक्षीदार-समूह एक-फेरी सहमती इंजिन।

घटना-इनपुट व क्रिया-आउटपुटद्वारे नेटवर्क व संग्रह लेअर्सला विच्छेदित करते; प्राधान्य मुख्य नोडवर संघर्ष नसल्यास एक-फेरीत स्लॉट सबमिट होतो, नोड्समधील स्पर्धा किंवा पॅरटिशन पुनर्स्थापनेनंतर स्वयंचलितपणे बहु-फेरी यादृच्छिक-प्राधान्य अभिसरणकडे परतते, तसेच हार्टबीट ट्रेलिंग व स्नॅपशॉट कम्प्रेस्ड इन्स्टॉलेशनही समर्थित आहे।

## वापराचे उदाहरण

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // साक्षीदार-समूहातील प्रत्येक नोडसाठी रेप्लिका स्टेट मशीन इनिशियलाइझ करा।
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

  // प्राधान्य मुख्य नोड एक-फेरीच्या द्रुत-पथाद्वारे सलग दोन कमांड्स सबमिट करतो।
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

  // सबमिट केलेल्या स्लॉटचे कम्प्रेस्ड स्नॅपशॉट तयार करा आणि इतिहास लॉग साफ करा।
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

## इंटरफेसचे स्पष्टीकरण

- `Replica`: IO-मुक्त साक्षीदार-समूह रेप्लिका स्टेट मशीन; `step` द्वारे `Input` प्रक्रिया करून `Action` ची यादी परत देते व `compact_through` द्वारे सबमिट केलेले स्लॉट ट्रंकेट करते।
- `ConsensusCfg` व `Snapshot`: साक्षीदार-समूहाची कॉन्फिगरेशन पॅरामीटर्स तसेच मागे पडलेल्या नोडच्या ट्रेलिंगसाठी स्नॅपशॉट वर्णन संरचना।
- `Input` व `Action`: बाह्य इनपुट-घटना (नेटवर्क एनव्हेलॉप, लॉजिकल क्लॉक टिक, स्थानिक प्रस्ताव, स्नॅपशॉट इन्स्टॉलेशन) व क्रियेची वाट पाहणारे प्रतिपरिणाम (पॅकेट पाठवणे, क्रमाने सबमिट करणे, स्नॅपशॉट विचारणे)।
- `Envelope` व `Msg`: नोड्समध्ये देवाणघेवाण होणारे रेकॉर्ड-अनुरोध, रेकॉर्ड-उत्तरे, निर्णय सूचना, ट्रेलिंग व हार्टबीट संदेश।
- `SlotProposer`, `Register` व `Summary`: एका स्लॉटच्या प्रस्ताव स्टेट मशीन तसेच अंतराल-सारांश रेकॉर्डरची अंमलबजावणी।
- `Slot`, `Step`, `ValueKey`, `Proposal` व `PriorityRng`: लॉग स्लॉट, लॉजिकल स्टेप क्रमांक, जागतिक मूल्य-ओळख, प्राधान्यानुसार क्रमबद्ध प्रस्ताव व नियतात्मक यादृच्छिक-संख्या जनरेटर।
- `ConsensusErr` व `ConsensusResult`: कॉन्फिगरेशन सत्यापन, सदस्य-संच, लोड-मर्यादा, कालबाह्य स्नॅपशॉट व सबमिट न झालेली कम्प्रेशन यांसारख्या त्रुटी-व्याख्या।

## अवलंबित्वे

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
