# quepaxa_io

IO இயக்கி இல்லாத QuePaxa சாட்சிக் குழுவின் ஒற்றைச் சுற்று ஒப்புதல் இயந்திரம்.

நிகழ்வு உள்ளீடுகள் மற்றும் செயல்பாட்டு வெளியீடுகள் மூலம் நெட்வொர்க் மற்றும் சேமிப்பக அடுக்குகளைப் பிரித்து, மோதல் இல்லாதபோது முன்னுரிமை பெறும் முதன்மை நோடு ஒற்றைச் சுற்றில் ச்லாட்டை அனுமதிக்கிறது; நோடுகள் போட்டியிடும்போது அல்லது பிரிவு மீட்கப்படும்போது தானாகவே பல சுற்றுகள் கொண்ட சீரற்ற முன்னுரிமை ஒத்திசைவுக்குத் திரும்புகிறது; மேலும் ஹார்ட்பீட் துரத்தல் மற்றும் ஸ்னாப்ஷாட் அழுத்தல் நிறுவலை ஆதரிக்கிறது.

## பயன்பாட்டு எடுத்துக்காட்டு

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // சாட்சிக் குழுவின் ஒவ்வொரு நோட்டிற்கும் நகல் நிலை இயந்திரத்தைத் தொடங்குதல்.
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

  // முன்னுரிமை பெறும் முதன்மை நோடு ஒற்றைச் சுற்று விரைவுப் பாதையைக் கொண்டு தொடர்ச்சியாக இரண்டு கட்டளைகளை அனுமதிக்கிறது.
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

  // அனுமதிக்கப்பட்ட ச்லாட்டுகளின் அழுத்தப்பட்ட ஸ்னாப்ஷாட்டை உருவாக்கி, பழைய குறிப்பேடுகளை அழித்தல்.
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

## இடைமுக விளக்கம்

- `Replica`：IO இல்லாத சாட்சிக் குழு நகல் நிலை இயந்திரம்; `step` மூலம் `Input`-ஐக் கையான்று `Action` பட்டியலைத் திருப்பித் தருகிறது; `compact_through` மூலம் அனுமதிக்கப்பட்ட ச்லாட்டுகளை வெட்டுகிறது.
- `ConsensusCfg` மற்றும் `Snapshot`：சாட்சிக் குழு அமைப்பு அளவுருக்கள் மற்றும் பின்தங்கிய நோடுகள் துரத்துவதற்கான ஸ்னாப்ஷாட் விவரக்கட்டமைப்பு.
- `Input` மற்றும் `Action`：வெளிப்புற உள்ளீட்டு நிகழ்வுகள் (நெட்வொர்க் ஓவறைகள், தர்க்க மணி நேர அடிக்கள், உள்ளூர் முன்மொழிவுகள், ஸ்னாப்ஷாட் நிறுவல்கள்) மற்றும் செயல்படுத்த வேண்டிய பக்க விளைவுகள் (செய்தி அனுப்புதல், வரிசையாக அனுமதித்தல், ஸ்னாப்ஷாட்டைக் கோருதல்).
- `Envelope` மற்றும் `Msg`：நோடுகளுக்கு இடையே பரிமாறப்படும் பதிவு கோரிக்கைகள், பதிவு பதில்கள், தீர்மான அறிவிப்புகள், துரத்தல் மற்றும் ஹார்ட்பீட் செய்திகள்.
- `SlotProposer`, `Register` மற்றும் `Summary`：ஒற்றைச் ச்லாட் முன்மொழிவு நிலை இயந்திரம் மற்றும் இடைவெளி சுருக்கப் பதிவேற்றி செயல்பாடு.
- `Slot`, `Step`, `ValueKey`, `Proposal` மற்றும் `PriorityRng`：குறிப்பேடு ச்லாட்டுகள், தர்க்கப் படிநிலை எண்கள், உலகளாவிய மதிப்பு அடையாளங்கள், முன்னுரிமைப்படி வரிசைப்படுத்தப்பட்ட முன்மொழிவுகள் மற்றும் தீர்மானகர சீரற்ற எண் உருவாக்கி.
- `ConsensusErr` மற்றும் `ConsensusResult`：அமைப்புச் சரிபார்ப்பு, உறுப்பினர் தொகுப்பு, சுமை வரம்பு, காலாவதியான ஸ்னாப்ஷாட் மற்றும் அனுமதிக்கப்படாத அழுத்தல் போன்ற பிழை வரையறைகள்.

## சார்புகள்

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
