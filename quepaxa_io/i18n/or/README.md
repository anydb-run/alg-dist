# quepaxa_io

IO ଡ୍ରାଇଭର୍‌ବିହୀନ QuePaxa ସାକ୍ଷୀ ଗ୍ରୁପ୍‌ର ଏକକ-ରାଉଣ୍ଡ ସହମତି ଇଞ୍ଜିନ୍।

ଇଭେଣ୍ଟ୍ ଇନ୍‌ପୁଟ୍ ଓ କାର୍ଯ୍ୟ ଆଉଟ୍‌ପୁଟ୍ ମାଧ୍ୟମରେ ନେଟୱର୍କ ଓ ଷ୍ଟୋରେଜ୍ ସ୍ତରକୁ ଅଲଗା କରେ; ପ୍ରାଥମିକ ମୁଖ୍ୟ ନୋଡ୍ କୌଣସି ସଂଘର୍ଷ ନଥିଲେ ଏକ ରାଉଣ୍ଡରେ ସ୍ଲଟ୍ ଜମା କରେ, ନୋଡ୍‌ଗୁଡ଼ିକ ମଧ୍ୟରେ ପ୍ରତିଯୋଗିତା କିମ୍ବା ପାର୍ଟିସନ୍ ପୁନରୁଦ୍ଧାର ହେଲେ ସ୍ୱୟଂଚାଳିତ ଭାବେ ବହୁ-ରାଉଣ୍ଡ ଯାଦୃଚ୍ଛିକ ପ୍ରାଥମିକତା ଅଭିସରଣକୁ ଫେରେ, ଏବଂ ହାର୍ଟବିଟ୍ ଅନୁସରଣ ଓ ସ୍ନାପଶଟ୍ ସଂକୋଚନ ଇନ୍‌ଷ୍ଟଲେସନ୍‌କୁ ମଧ୍ୟ ସମର୍ଥନ କରେ।

## ବ୍ୟବହାର ଉଦାହରଣ

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // ସାକ୍ଷୀ ଗ୍ରୁପ୍‌ର ପ୍ରତ୍ୟେକ ନୋଡ୍ ପାଇଁ ରେପ୍ଲିକା ସ୍ଥିତି-ଯନ୍ତ୍ରକୁ ଆରମ୍ଭ କରନ୍ତୁ।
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

  // ପ୍ରାଥମିକ ମୁଖ୍ୟ ନୋଡ୍ ଏକକ-ରାଉଣ୍ଡ ଦ୍ରୁତ ପଥ ମାଧ୍ୟମରେ ଲଗାତାର ଦୁଇଟି କମାଣ୍ଡ ଜମା କରେ।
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

  // ଜମା ହୋଇଥିବା ସ୍ଲଟ୍‌ର ସଂକୋଚିତ ସ୍ନାପଶଟ୍ ସୃଷ୍ଟି କରନ୍ତୁ ଏବଂ ପୁରୁଣା ଲଗ୍‌ଗୁଡ଼ିକୁ ସଫା କରନ୍ତୁ।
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

## ଇଣ୍ଟରଫେସ୍ ବିବରଣୀ

- `Replica`: IO ଡ୍ରାଇଭର୍‌ବିହୀନ ସାକ୍ଷୀ ଗ୍ରୁପ୍ ରେପ୍ଲିକା ସ୍ଥିତି-ଯନ୍ତ୍ର; `step` ମାଧ୍ୟମରେ `Input` ପ୍ରକ୍ରିୟାକରଣ କରି `Action` ତାଲିକା ଫେରାଏ ଏବଂ `compact_through` ମାଧ୍ୟମରେ ଜମା ହୋଇଥିବା ସ୍ଲଟ୍‌ଗୁଡ଼ିକୁ କାଟିଦିଏ।
- `ConsensusCfg` ଓ `Snapshot`: ସାକ୍ଷୀ ଗ୍ରୁପ୍ କନଫିଗରେସନ୍ ପାରାମିଟର୍ ଏବଂ ପଛରେ ରହିଥିବା ନୋଡ୍‌ଗୁଡ଼ିକର ଅନୁସରଣ ପାଇଁ ବ୍ୟବହୃତ ସ୍ନାପଶଟ୍ ବିବରଣୀ ଢାଞ୍ଚା।
- `Input` ଓ `Action`: ବାହ୍ୟ ଇନ୍‌ପୁଟ୍ ଇଭେଣ୍ଟ୍ (ନେଟୱର୍କ ଏନଭେଲପ୍, ଲଜିକାଲ୍ କ୍ଲକ୍ ଟିକ୍, ସ୍ଥାନୀୟ ପ୍ରସ୍ତାବ, ସ୍ନାପଶଟ୍ ଇନ୍‌ଷ୍ଟଲେସନ୍) ଏବଂ ନିଷ୍ପାଦନ କରାଯିବାକୁ ଥିବା ପାର୍ଶ୍ୱ ପ୍ରଭାବ (ସନ୍ଦେଶ ପଠାଇବା, କ୍ରମାନୁସାରେ ଜମା କରିବା, ସ୍ନାପଶଟ୍ ଅନୁରୋଧ କରିବା)।
- `Envelope` ଓ `Msg`: ନୋଡ୍‌ଗୁଡ଼ିକ ମଧ୍ୟରେ ଆଦାନ-ପ୍ରଦାନ ହେଉଥିବା ରେକର୍ଡ ଅନୁରୋଧ, ରେକର୍ଡ ପ୍ରତିଉତ୍ତର, ନିଷ୍ପତ୍ତି ସୂଚନା, ଅନୁସରଣ ଓ ହାର୍ଟବିଟ୍ ସନ୍ଦେଶ।
- `SlotProposer`, `Register` ଓ `Summary`: ଏକକ ସ୍ଲଟ୍ ପ୍ରସ୍ତାବ ସ୍ଥିତି-ଯନ୍ତ୍ର ଏବଂ ଅବଧି ସାରାଂଶ ରେକର୍ଡର୍ କାର୍ଯ୍ୟାନ୍ୱୟନ।
- `Slot`, `Step`, `ValueKey`, `Proposal` ଓ `PriorityRng`: ଲଗ୍ ସ୍ଲଟ୍, ଲଜିକାଲ୍ ଷ୍ଟେପ୍ ନମ୍ବର, ବିଶ୍ୱବ୍ୟାପୀ ମୂଲ୍ୟ ଚିହ୍ନକ, ପ୍ରାଥମିକତା ଅନୁସାରେ କ୍ରମବଦ୍ଧ ପ୍ରସ୍ତାବ ଏବଂ ନିର୍ଦ୍ଧାରଣାତ୍ମକ ଯାଦୃଚ୍ଛିକ ସଂଖ୍ୟା ଜେନେରେଟର୍।
- `ConsensusErr` ଓ `ConsensusResult`: କନଫିଗରେସନ୍ ଯାଞ୍ଚ, ସଦସ୍ୟ ସମୁଚ୍ଚୟ, ଲୋଡ୍ ସୀମା, ସମୟସୀମା ଉତ୍ତୀର୍ଣ୍ଣ ସ୍ନାପଶଟ୍ ଏବଂ ଅଜମା ସଂକୋଚନ ସମ୍ବନ୍ଧୀୟ ତ୍ରୁଟି ସଂଜ୍ଞା।

## ନିର୍ଭରତା

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
