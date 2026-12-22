# quepaxa_io

IO-ਮੁਕਤ QuePaxa ਸਾਖੀ ਸਮੂਹ ਇੱਕ-ਰਾਊਂਡ ਕਨਸੈਂਸਸ ਇੰਜਣ।

ਇਵੈਂਟ-ਇੰਪੁੱਟ ਅਤੇ ਐਕਸ਼ਨ-ਆਉਟਪੁੱਟ ਦੁਆਰਾ ਨੈੱਟਵਰਕ ਅਤੇ ਸਟੋਰੇਜ਼ ਪਰਤਾਂ ਨੂੰ ਛੇੜ-ਛਾੜ ਤੋਂ ਆਜ਼ਾਦ ਕੀਤਾ ਜਾਂਦਾ ਹੈ; ਪ੍ਰਧਾਨ ਨੋਡ ਕੋਈ ਟਕਰਾਅ ਨਾ ਹੋਵੇ ਤਾਂ ਇੱਕ ਰਾਊਂਡ ਵਿੱਚ ਸਲਾਟ ਕਮਿੱਟ ਕਰਦਾ ਹੈ, ਨੋਡ ਪ੍ਰਭਾਵਨਾ ਜਾਂ ਪਾਰਟੀਸ਼ਨ-ਬਹਾਲੀ 'ਤੇ ਕਈ-ਰਾਊਂਡ ਰੈਂਡਮ ਪ੍ਰਾਇਓਰਿਟੀ ਕਨਵਰਜੈਂਸ ਵੱਲ ਆਪਣੇ-ਆਪ ਵਾਪਸੀ ਕਰਦਾ ਹੈ, ਅਤੇ ਹੈਰਟਬੀਟ-ਕੈਚਅੱਪ ਤੇ ਸਨੈਪਸ਼ੋਟ ਕੰਪਰੈਸ਼ਨ-ਇੰਸਟੋਲ ਦਾ ਸਮਰਥਨ ਕਰਦਾ ਹੈ।

## ਵਰਤੋਂ ਉਦਾਹਰਨ

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // ਸਾਖੀ ਸਮੂਹ ਦੇ ਹਰ ਨੋਡ ਲਈ ਰਿਪਲੀਕਾ ਸਟੇਟ-ਮਸ਼ੀਨ ਸ਼ੁਰੂਆਤ ਕਰੋ।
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

  // ਪ੍ਰਧਾਨ ਨੋਡ ਇੱਕ-ਰਾਊਂਡ ਫਾਸਟ-ਪਾਥ ਰਾਹੀਂ ਲਗਾਤਾਰ ਦੋ ਹਦਾਇਤਾਂ ਕਮਿੱਟ ਕਰਦਾ ਹੈ।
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

  // ਕਮਿੱਟ ਹੋਏ ਸਲਾਟਾਂ ਦਾ ਸੰਕੁਚਿਤ ਸਨੈਪਸ਼ੋਟ ਬਣਾਓ ਅਤੇ ਪੁਰਾਤਨ ਲਾਗ ਸਫ਼ਾ ਕਰੋ।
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

## ਇੰਟਰਫੇਸ ਵਰਣਨ

- `Replica`: IO-ਮੁਕਤ ਸਾਖੀ ਸਮੂਹ ਰਿਪਲੀਕਾ ਸਟੇਟ-ਮਸ਼ੀਨ, ਜੋ `step` ਰਾਹੀਂ `Input` ਸੰਭਾਲਦੀ ਹੈ ਅਤੇ `Action` ਸੂਚੀ ਮੌਜੂਦਾ ਕਰਦੀ ਹੈ; `compact_through` ਰਾਹੀਂ ਕਮਿੱਟ ਹੋਏ ਸਲਾਟਾਂ ਨੂੰ ਟ੍ਰੰਕੇਟ ਕਰਦੀ ਹੈ।
- `ConsensusCfg` ਅਤੇ `Snapshot`: ਸਾਖੀ ਸਮੂਹ ਦੇ ਸੰਰਚਨਾ ਪੈਰਾਮੀਟਰ ਅਤੇ ਪਿੱਛੇ-ਮੁਹਾਂ ਨੋਡਾਂ ਦੇ ਕੈਚਅੱਪ ਲਈ ਸਨੈਪਸ਼ੋਟ ਵਰਣਨ ਸੰਰਚਨਾ।
- `Input` ਅਤੇ `Action`: ਬਾਹਰੀ ਇੰਪੁੱਟ ਘਟਨਾਵਾਂ (ਨੈੱਟਵਰਕ ਈਨਵੈਲਪ, ਲੌਜਿਕਲ-ਕਲਾਕ ਟਿੱਕ, ਲੋਕਲ ਪ੍ਰਾਪੋਜ਼ਲ, ਸਨੈਪਸ਼ੋਟ-ਇੰਸਟੋਲ) ਅਤੇ ਸੰਭਾਵੀ ਪ੍ਰਭਾਵ-ਕਾਰਕ (ਪੈਕੇਜ਼-ਭੇਜਣ, ਕ੍ਰਮ-ਅਨੁਸਾਰ ਕਮਿੱਟ, ਸਨੈਪਸ਼ੋਟ-ਬੇਨਤੀ)।
- `Envelope` ਅਤੇ `Msg`: ਨੋਡਾਂ ਵਿਚਕਾਰ ਅਦਲਾ-ਬਦਲੀ ਹੋਣ ਵਾਲੇ ਰਿਕਾਰਡ-ਬੇਨਤੀ, ਰਿਕਾਰਡ-ਜਵਾਬ, ਰਿਜ਼ੋਲਿਊਸ਼ਨ-ਸੂਚਨਾ, ਕੈਚਅੱਪ ਅਤੇ ਹੈਰਟਬੀਟ ਸੁਨੇਹੇ।
- `SlotProposer`, `Register` ਅਤੇ `Summary`: ਇੱਕ-ਸਲਾਟ ਪ੍ਰਾਪੋਸਲ ਸਟੇਟ-ਮਸ਼ੀਨ ਅਤੇ ਇੰਟਰਵਲ-ਸੰਖੇਪ ਰਿਕਾਰਡਰ ਅੰਦਾਜ਼ਾ।
- `Slot`, `Step`, `ValueKey`, `Proposal` ਅਤੇ `PriorityRng`: ਲਾਗ-ਸਲਾਟ, ਲੌਜਿਕਲ-ਸਟੈਪ ਨੰਬਰ, ਗਲੋਬਲ-ਮੁੱਲ ਪਹਿਚਾਣ, ਪ੍ਰਾਇਓਰਿਟੀ-ਅਨੁਸਾਰ ਦੋਲਾਵੀ ਪ੍ਰਾਪੋਜ਼ਲ ਅਤੇ ਨਿਰਧਿਸ਼ਟ ਰੈਂਡਮ-ਨੰਬਰ ਜਨਰੇਟਰ।
- `ConsensusErr` ਅਤੇ `ConsensusResult`: ਸੰਰਚਨਾ-ਪ੍ਰਮਾਣੀਕਰਣ, ਮੈਂਬਰ-ਸੈੱਟ, ਲੋਡ-ਹੱਦ, ਅਨੁਕੂਲ-ਸਨੈਪਸ਼ੋਟ ਅਤੇ ਅਣਕਮਿੱਟ-ਕੰਪੈਕਸ਼ਨ ਵਰਗੀਆਂ ਗਲਤੀ-ਪਰਿਭਾਸ਼ਾਵਾਂ।

## ਨਿਰਭਰਤਾਵਾਂ

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
