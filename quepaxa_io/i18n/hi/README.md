# quepaxa_io

बिना IO ड्राइवर वाला QuePaxa विटनेस ग्रुप सिंगल-राउंड कंसेंसस इंजन।

इवेंट इनपुट और एक्शन आउटपुट के माध्यम से नेटवर्क और स्टोरेज लेयर को डिकपल किया जाता है; जब कोई टकराव न हो, प्रीफ़्रेंड प्राइमरी नोड एक ही राउंड में स्लॉट सबमिट करता है, नोड प्रतिस्पर्धा या पार्टिशन रिकवरी के दौरान स्वचालित रूप से मल्टी-राउंड रैंडम प्रायोरिटी कन्वर्जेंस पर वापस आ जाता है, और हार्टबीट ट्रैकिंग तथा स्नैपशॉट कंप्रेशन इंस्टॉलेशन का समर्थन करता है।

## उपयोग का उदाहरण

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // विटनेस ग्रुप के प्रत्येक नोड के लिए रेप्लिका स्टेट मशीन इनिशियलाइज़ करें।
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

  // प्रीफ़्रेंड प्राइमरी नोड सिंगल-राउंड फ़ास्ट पाथ के माध्यम से लगातार दो कमांड सबमिट करता है।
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

  // सबमिट किए गए स्लॉट का कंप्रेस्ड स्नैपशॉट बनाएँ और पुराने लॉग क्लीयर करें।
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

## इंटरफ़ेस विवरण

- `Replica`: बिना IO वाला विटनेस ग्रुप रेप्लिका स्टेट मशीन, जो `step` के माध्यम से `Input` को प्रोसेस करता है और `Action` की सूची लौटाता है, तथा `compact_through` के माध्यम से सबमिट किए गए स्लॉट को ट्रंकेट करता है।
- `ConsensusCfg` और `Snapshot`: विटनेस ग्रुप कॉन्फ़िगरेशन पैरामीटर और पिछड़े नोड्स की ट्रैकिंग के लिए उपयोग की जाने वाली स्नैपशॉट डिस्क्रिप्शन संरचना।
- `Input` और `Action`: बाहरी इनपुट इवेंट (नेटवर्क एनवेलप, लॉजिकल क्लॉक टिक, लोकल प्रपोज़ल, स्नैपशॉट इंस्टॉलेशन) और निष्पादित किए जाने वाले साइड इफ़ेक्ट (पैकेट भेजना, क्रमबद्ध सबमिशन, स्नैपशॉट अनुरोध)।
- `Envelope` और `Msg`: नोड्स के बीच आदान-प्रदान किए जाने वाले रिकॉर्ड अनुरोध, रिकॉर्ड प्रतिक्रिया, रिज़ॉल्यूशन नोटिफ़िकेशन, ट्रैकिंग और हार्टबीट मैसेज।
- `SlotProposer`, `Register` और `Summary`: सिंगल-स्लॉट प्रपोज़ल स्टेट मशीन और इंटरवल समरी रिकॉर्डर का कार्यान्वयन।
- `Slot`, `Step`, `ValueKey`, `Proposal` और `PriorityRng`: लॉग स्लॉट, लॉजिकल स्टेप नंबर, ग्लोबल वैल्यू आइडेंटिफ़ायर, प्रायोरिटी के अनुसार क्रमबद्ध प्रपोज़ल और डिटर्मिनिस्टिक रैंडम नंबर जनरेटर।
- `ConsensusErr` और `ConsensusResult`: कॉन्फ़िगरेशन वैलिडेशन, मेंबरशिप सेट, लोड सीमा, एक्सपायर्ड स्नैपशॉट और अनसबमिटेड कंप्रेशन जैसी त्रुटियों की परिभाषाएँ।

## डिपेंडेंसी

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
