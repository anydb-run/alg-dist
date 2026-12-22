# quepaxa_io

बिना IO ड्राइभ भएको QuePaxa साक्षी समूहको एक-चरणीय सहमति इन्जिन।

इभेन्ट इनपुट र एक्सन आउटपुटमार्फत नेटवर्क तथा स्टोरेज तहलाई वियुक्त गर्छ; प्राथमिक मुख्य नोडले कुनै टकराव नभएको अवस्थामा एकै चरणमा स्लट सबमिट गर्छ, नोडहरूबीच प्रतिस्पर्धा वा पार्टिसन पुनर्स्थापना हुँदा स्वतः बहु-चरणीय यादृच्छिक प्राथमिकता अभिसरणमा फर्कन्छ, र हार्टबिट ट्रेलिङ तथा स्न्यापशट कम्प्रेसन इन्स्टलेसनलाई समर्थन गर्छ।

## प्रयोग उदाहरण

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // साक्षी समूहका प्रत्येक नोडका लागि रेप्लिका स्टेट मेसिन इनिसियलाइज गर्नुहोस्।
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

  // प्राथमिक मुख्य नोडले एक-चरणीय द्रुत पथमार्फत लगातार दुई कमाण्ड सबमिट गर्छ।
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

  // सबमिट भइसकेका स्लटको कम्प्रेस्ड स्न्यापशट जनरेट गरी पुराना लगहरू सफा गर्नुहोस्।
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

## इन्टरफेस विवरण

- `Replica`: बिना IO साक्षी समूहको रेप्लिका स्टेट मेसिन; `step` मार्फत `Input` प्रशोधन गरी `Action` को सूची फिर्ता गर्छ र `compact_through` मार्फत सबमिट भइसकेका स्लट काट्छ।
- `ConsensusCfg` र `Snapshot`: साक्षी समूहका कन्फिगरेसन प्यारामिटर तथा पछि परेका नोडलाई ट्रेल गर्न प्रयोग हुने स्न्यापशट विवरण संरचना।
- `Input` र `Action`: बाह्य इनपुट इभेन्टहरू (नेटवर्क इनभेलप, लोजिकल क्लक टिक, स्थानीय प्रस्ताव, स्न्यापशट इन्स्टलेसन) र कार्यान्वयन गर्नुपर्ने साइड इफेक्टहरू (संदेश पठाउने, क्रमबद्ध रूपमा सबमिट गर्ने, स्न्यापशट अनुरोध गर्ने)।
- `Envelope` र `Msg`: नोडहरूबीच आदानप्रदान हुने रेकर्ड अनुरोध, रेकर्ड प्रत्युत्तर, निर्णय सूचना, ट्रेलिङ र हार्टबिट संदेशहरू।
- `SlotProposer`, `Register` र `Summary`: एकल स्लट प्रस्ताव स्टेट मेसिन तथा अन्तराल सारांश रेकर्डरको कार्यान्वयन।
- `Slot`, `Step`, `ValueKey`, `Proposal` र `PriorityRng`: लग स्लट, लोजिकल स्टेप नम्बर, वैश्विक मान पहिचानकर्ता, प्राथमिकताअनुसार क्रमबद्ध प्रस्तावहरू र नियतात्मक यादृच्छिक सङ्ख्या जनरेटर।
- `ConsensusErr` र `ConsensusResult`: कन्फिगरेसन सत्यापन, सदस्य समुच्चय, पेलोड सीमा, समाप्त भइसकेको स्न्यापशट र सबमिट नभएको कम्प्रेसनलगायत त्रुटि परिभाषाहरू।

## निर्भरताहरू

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
