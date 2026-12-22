# quepaxa_io

બિન-IO ડ્રાઇવવાળું QuePaxa સાક્ષી સમૂહનું એક-રાઉન્ડ સંહેતિ એન્જિન.

ઘટના-ઇનપુટ અને ક્રિયા-આઉટપુટ દ્વારા નેટવર્ક અને સ્ટોરેજ સ્તરોને અલગ કરે છે; પ્રાથમિક નોડ વિના સંઘર્ષે એક રાઉન્ડમાં સ્લોટ સબમિટ કરે છે, નોડ સ્પર્ધા અથવા પાર્ટિશન પુનઃસ્થાપન સમયે સ્વચાલિત રીતે બહુ-રાઉન્ડ યાદૃચ્છિક પ્રાથમિકતા-આધારિત અભિસરણમાં પાછું જાય છે, અને હાર્ટબીટ ટ્રેકિંગ તથા સ્નેપશોટ કમ્પ્રેશન ઇન્સ્ટોલેશનનું સપોર્ટ કરે છે.

## ઉપયોગનું ઉદાહરણ

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // સાક્ષી સમૂહના દરેક નોડ માટે રેપ્લિકા સ્ટેટ મશીન ઇનિશિયલાઇઝ કરો.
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

  // પ્રાથમિક નોડ એક-રાઉન્ડના ઝડપી પાથ દ્વારા સતત બે કમાન્ડ સબમિટ કરે છે.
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

  // સબમિટ થયેલા સ્લોટનું કમ્પ્રેસ્ડ સ્નેપશોટ બનાવો અને જૂના લૉગ્સ સાફ કરો.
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

## ઇન્ટરફેસ વિવરણી

- `Replica`: બિન-IO સાક્ષી સમૂહનું રેપ્લિકા સ્ટેટ મશીન; `step` દ્વારા `Input` સંભાળીને `Action` ની યાદી પરત કરે છે અને `compact_through` દ્વારા સબમિટ થયેલા સ્લોટ્સને ટ્રંકેટ કરે છે.
- `ConsensusCfg` અને `Snapshot`: સાક્ષી સમૂહના કૉન્ફિગરેશન પરિમાણો તથા પાછળ રહી ગયેલા નોડોની ટ્રેકિંગ માટેની સ્નેપશોટ-વિવરણી સંરચના.
- `Input` અને `Action`: બાહ્ય ઇનપુટ ઘટનાઓ (નેટવર્ક એનવલોપ, લૉજિકલ ક્લોક ટિક, સ્થાનિક પ્રસ્તાવ, સ્નેપશોટ ઇન્સ્ટોલેશન) અને નિષ્પાદનાધીન સાઇડ ઇફેક્ટ્સ (પેકેટ મોકલવું, ક્રમબદ્ધ સબમિશન, સ્નેપશોટની વિનંતી).
- `Envelope` અને `Msg`: નોડો વચ્ચે આપ-લે થતા રેકોર્ડ અનુરોધ, રેકોર્ડ પ્રતિભાવ, નિર્ણય સૂચના, ટ્રેકિંગ અને હાર્ટબીટ સંદેશો.
- `SlotProposer`, `Register` અને `Summary`: એક સ્લોટના પ્રસ્તાવના સ્ટેટ મશીન તથા અંતરાલ-સારાંશ રેકોર્ડરનું અમલીકરણ.
- `Slot`, `Step`, `ValueKey`, `Proposal` અને `PriorityRng`: લૉગ સ્લોટ, લૉજિકલ સ્ટેપ નંબર, વૈશ્વિક મૂલ્ય ઓળખ, પ્રાથમિકતા અનુસાર ક્રમબદ્ધ પ્રસ્તાવો અને નિર્ધારિત યાદૃચ્છિક સંખ્યા જનિત્ર.
- `ConsensusErr` અને `ConsensusResult`: કૉન્ફિગરેશન સત્યાપન, સભ્ય સમૂહ, પેલોડ મર્યાદા, સમયગાળો પૂરો થયેલા સ્નેપશોટ અને અસબમિટેડ કમ્પ્રેશન સહિતની ત્રુટિઓની વ્યાખ્યાઓ.

## આધારિત ઘટકો

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
