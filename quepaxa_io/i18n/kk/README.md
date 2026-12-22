# quepaxa_io

IO драйвері жоқ QuePaxa куәгерлер тобының бір раундты консенсус қозғалтқышы.

Оқиға енгізуі мен әрекет шығаруы арқылы желілік және сақтау қабаттарын ажыратады; негізгі түйін қайшылық болмағанда бір раундта слотты жібереді, түйіндер арасындағы бәсекелестік немесе бөліністі қалпына келтіру кезінде автоматты түрде көп раундты кездейсоқ басымдықпен жинақталуға ауысады, сондай-ақ жүрек соғысы арқылы қуып жетуді және снэпшотты сығып орнатуды қолдайды.

## Қолдану мысалы

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Куәгерлер тобының әрбір түйіні үшін репликалық күй машинасын бастапқы күйге келтіру.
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

  // Негізгі түйін бір раундты жылдам арна арқылы екі пәрменді қатарынан жібереді.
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

  // Жіберілген слоттардың сығылған снэпшотын жасап, тарихи журналдарды тазалау.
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

## Интерфейстерге түсініктеме

- `Replica`: IO драйвері жоқ куәгерлер тобының репликалық күй машинасы; `step` арқылы `Input` деректерін өңдеп, `Action` тізімін қайтарады, ал `compact_through` арқылы жіберілген слоттарды қысқартады.
- `ConsensusCfg` және `Snapshot`: куәгерлер тобының конфигурациялық параметрлері мен артта қалған түйіндерді қуып жету үшін қажет снэпшот сипаттамаларының құрылымы.
- `Input` және `Action`: сыртқы енгізу оқиғалары (желілік конверттер, логикалық сағаттың соққылары, жергілікті ұсыныстар, снэпшоттарды орнату) және орындалатын қосалқы әсерлер (пакет жіберу, ретімен жіберу, снэпшот сұрау).
- `Envelope` және `Msg`: түйіндер арасында алмасатын жазбалау сұраулары, жазбалау жауаптары, шешім туралы хабарламалар, қуып жету және жүрек соғысы хабарлары.
- `SlotProposer`, `Register` және `Summary`: бір слотты ұсыну күй машинасы мен аралық қорытындыларды жазбалаушының іске асырылуы.
- `Slot`, `Step`, `ValueKey`, `Proposal` және `PriorityRng`: журнал слоттары, логикалық қадам нөмірлері, құндылықтардың жалпы белгілері, басымдық бойынша реттелген ұсыныстар және детерминирленген кездейсоқ сандар генераторы.
- `ConsensusErr` және `ConsensusResult`: конфигурацияны тексеру, мүшелер жиыны, жүктеменің жоғарғы шегі, жарамдылық мерзімі өткен снэпшоттар және жіберілмеген сығылған деректер сияқты қателердің анықтамалары.

## Тәуелділіктер

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
