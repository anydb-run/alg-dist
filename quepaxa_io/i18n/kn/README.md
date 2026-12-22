# quepaxa_io

IO ಡ್ರೈವರ್‌ಗಳಿಲ್ಲದ QuePaxa ಸಾಕ್ಷಿ ಗುಂಪಿನ ಏಕ-ಸುತ್ತಿನ ಸಮ್ಮತಿ ಎಂಜಿನ್.

ಘಟನಾ ಇನ್‌ಪುಟ್ ಮತ್ತು ಕ್ರಿಯಾ ಔಟ್‌ಪುಟ್‌ಗಳ ಮೂಲಕ ನೆಟ್‌ವರ್ಕ್ ಹಾಗೂ ಸ್ಟೋರೇಜ್ ಪದರಗಳನ್ನು ವಿಚ್ಛೇದಿಸುತ್ತದೆ; ಘರ್ಷಣೆಯಿಲ್ಲದ ಸಂದರ್ಭದಲ್ಲಿ ಪ್ರಾಥಮಿಕ ನೋಡ್ ಒಂದೇ ಸುತ್ತಿನಲ್ಲಿ ಸ್ಲಾಟ್‌ಗಳನ್ನು ಸಲ್ಲಿಸುತ್ತದೆ. ನೋಡ್‌ಗಳ ನಡುವೆ ಸ್ಪರ್ಧೆ ಅಥವಾ ವಿಭಜನೆ ಮರುಸ್ಥಾಪನೆ ಸಂಭವಿಸಿದಾಗ ಸ್ವಯಂಚಾಲಿತವಾಗಿ ಬಹು-ಸುತ್ತಿನ ಯಾದೃಚ್ಛಿಕ ಆದ್ಯತಾ ಸಂಯೋಜನೆಗೆ ಹಿಂದೆ ಸರಿಯುತ್ತದೆ; ಹೃದಯಸ್ಪಂದನ ಅನುಸರಣೆ ಮತ್ತು ಸ್ನ್ಯಾಪ್‌ಶಾಟ್ ಸಂಕೋಚನ ಅಳವಡಿಕೆಯನ್ನೂ ಬೆಂಬಲಿಸುತ್ತದೆ.

## ಬಳಕೆ ಉದಾಹರಣೆ

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // ಸಾಕ್ಷಿ ಗುಂಪಿನ ಪ್ರತಿಯೊಂದು ನೋಡ್‌ಗಾಗಿ ಪ್ರತಿಕೃತಿ ಸ್ಥಿತಿ ಯಂತ್ರವನ್ನು ಪ್ರಾರಂಭಿಸಿ.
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

  // ಪ್ರಾಥಮಿಕ ನೋಡ್ ಏಕ-ಸುತ್ತಿನ ವೇಗದ ಮಾರ್ಗದ ಮೂಲಕ ಸತತವಾಗಿ ಎರಡು ಆದೇಶಗಳನ್ನು ಸಲ್ಲಿಸುತ್ತದೆ.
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

  // ಸಲ್ಲಿಸಲಾದ ಸ್ಲಾಟ್‌ಗಳ ಸಂಕೋಚಿತ ಸ್ನ್ಯಾಪ್‌ಶಾಟ್ ಅನ್ನು ರಚಿಸಿ ಮತ್ತು ಹಳೆಯ ಲಾಗ್‌ಗಳನ್ನು ತೆರವುಗೊಳಿಸಿ.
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

## ಇಂಟರ್‌ಫೇಸ್ ವಿವರಣೆ

- `Replica`: IO ಡ್ರೈವರ್‌ಗಳಿಲ್ಲದ ಸಾಕ್ಷಿ ಗುಂಪಿನ ಪ್ರತಿಕೃತಿ ಸ್ಥಿತಿ ಯಂತ್ರ; `step` ಮೂಲಕ `Input` ಅನ್ನು ಸಂಸ್ಕರಿಸಿ `Action` ಪಟ್ಟಿಯನ್ನು ಹಿಂತಿರುಗಿಸುತ್ತದೆ ಮತ್ತು `compact_through` ಮೂಲಕ ಸಲ್ಲಿಸಲಾದ ಸ್ಲಾಟ್‌ಗಳನ್ನು ಕಡಿತಗೊಳಿಸುತ್ತದೆ.
- `ConsensusCfg` ಮತ್ತು `Snapshot`: ಸಾಕ್ಷಿ ಗುಂಪಿನ ಕಾನ್ಫಿಗರೇಶನ್ ಪ್ಯಾರಾಮೀಟರ್‌ಗಳು ಹಾಗೂ ಹಿಂದುಳಿದ ನೋಡ್‌ಗಳ ಅನುಸರಣೆಗೆ ಬಳಸುವ ಸ್ನ್ಯಾಪ್‌ಶಾಟ್ ವಿವರಣಾ ರಚನೆ.
- `Input` ಮತ್ತು `Action`: ಹೊರಗಿನ ಇನ್‌ಪುಟ್ ಘಟನೆಗಳು (ನೆಟ್‌ವರ್ಕ್ ಎನ್‌ವೆಲಪ್, ತಾರ್ಕಿಕ ಗಡಿಯಾರದ ಟಿಕ್, ಸ್ಥಳೀಯ ಪ್ರಸ್ತಾವನೆ, ಸ್ನ್ಯಾಪ್‌ಶಾಟ್ ಅಳವಡಿಕೆ) ಮತ್ತು ಕಾರ್ಯಗತಗೊಳಿಸಬೇಕಾದ ಪರಿಣಾಮಗಳು (ಸಂದೇಶ ಕಳುಹಿಸುವಿಕೆ, ಕ್ರಮಬದ್ಧ ಸಲ್ಲಿಕೆ, ಸ್ನ್ಯಾಪ್‌ಶಾಟ್ ಅನುರೋಧ).
- `Envelope` ಮತ್ತು `Msg`: ನೋಡ್‌ಗಳ ನಡುವೆ ವಿನಿಮಯವಾಗುವ ದಾಖಲಾತಿ ವಿನಂತಿಗಳು, ದಾಖಲಾತಿ ಪ್ರತಿಕ್ರಿಯೆಗಳು, ನಿರ್ಣಯ ಅಧಿಸೂಚನೆಗಳು, ಅನುಸರಣೆ ಮತ್ತು ಹೃದಯಸ್ಪಂದನ ಸಂದೇಶಗಳು.
- `SlotProposer`, `Register` ಮತ್ತು `Summary`: ಏಕ-ಸ್ಲಾಟ್ ಪ್ರಸ್ತಾವನಾ ಸ್ಥಿತಿ ಯಂತ್ರ ಹಾಗೂ ವ್ಯಾಪ್ತಿ ಸಾರಾಂಶ ದಾಖಲೆಗಾರನ ಅನುಷ್ಠಾನ.
- `Slot`, `Step`, `ValueKey`, `Proposal` ಮತ್ತು `PriorityRng`: ಲಾಗ್ ಸ್ಲಾಟ್‌ಗಳು, ತಾರ್ಕಿಕ ಹಂತ ಸಂಖ್ಯೆಗಳು, ಜಾಗತಿಕ ಮೌಲ್ಯ ಗುರುತುಗಳು, ಆದ್ಯತೆಯ ಪ್ರಕಾರ ಕ್ರಮೀಕರಿಸಿದ ಪ್ರಸ್ತಾವನೆಗಳು ಮತ್ತು ನಿರ್ಣಾಯಕ ಯಾದೃಚ್ಛಿಕ ಸಂಖ್ಯಾ ಜನಕ.
- `ConsensusErr` ಮತ್ತು `ConsensusResult`: ಕಾನ್ಫಿಗರೇಶನ್ ಪರಿಶೀಲನೆ, ಸದಸ್ಯರ ಸಮೂಹ, ಲೋಡ್ ಮಿತಿ, ಅವಧಿ ಮೀರಿದ ಸ್ನ್ಯಾಪ್‌ಶಾಟ್ ಮತ್ತು ಸಲ್ಲಿಸದ ಸಂಕೋಚನ ಸಂಬಂಧಿತ ದೋಷಗಳ ವ್ಯಾಖ್ಯಾನಗಳು.

## ಅವಲಂಬನೆಗಳು

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
