# quepaxa_io

IO drayverisiz QuePaxa guvohlar guruhi uchun bir bosqichli konsensus dvigateli.

Voqealarni kiritish va harakatlarni chiqarish orqali tarmoq va saqlash qatlamlarini ajratadi; afzal bosh tugun ziddiyat bo‘lmaganda slotlarni bir bosqichda tasdiqlaydi, tugunlar raqobati yoki bo‘linma tiklanishida esa avtomatik ravishda ko‘p bosqichli tasodifiy ustunlikka asoslangan yaqinlashuvga qaytadi hamda yurak urishini quvib yetish va snimni siqib o‘rnatishni qo‘llab-quvvatlaydi.

## Foydalanish misoli

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Guvohlar guruhi har bir tuguni uchun ko‘chirma holat mashinasini dastlabki holatga keltirish.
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

  // Afzal bosh tugun bir bosqichli tezkor yo‘l orqali ketma-ket ikkita buyruqni tasdiqlaydi.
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

  // Tasdiqlangan slotlarning siqilgan snimini yaratish va tarixiy loglarni tozalash.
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

## Interfeys tavsifi

- `Replica`: IO drayverisiz guvohlar guruhi ko‘chirmasining holat mashinasi; `step` orqali `Input` ni qayta ishlaydi va `Action` ro‘yxatini qaytaradi, `compact_through` orqali esa tasdiqlangan slotlarni qisqartiradi.
- `ConsensusCfg` va `Snapshot`: guvohlar guruhi konfiguratsiya parametrlari hamda ortda qolgan tugunlarni quvib yetish uchun snim tavsifi tuzilmasi.
- `Input` va `Action`: tashqi kirish voqealari (tarmoq konvertlari, mantiqiy soat impulslari, mahalliy takliflar, snimni o‘rnatish) hamda bajarilishi kutilayotgan yon ta’sirlar (paket yuborish, tartib bilan tasdiqlash, snim so‘rash).
- `Envelope` va `Msg`: tugunlar o‘rtasida almashiladigan yozuv so‘rovlari, yozuv javoblari, qaror bildirishnomalari, quvib yetish va yurak urishi xabarlari.
- `SlotProposer`, `Register` va `Summary`: bitta slot taklifi holat mashinasi va oraliq yig‘indi yozuvchisi implementatsiyasi.
- `Slot`, `Step`, `ValueKey`, `Proposal` va `PriorityRng`: log slotlari, mantiqiy qadam raqami, global qiymat identifikatori, ustunlik bo‘yicha tartiblangan takliflar hamda deterministik tasodifiy son generatori.
- `ConsensusErr` va `ConsensusResult`: konfiguratsiyani tekshirish, a’zolar to‘plami, yuklama chegarasi, muddati o‘tgan snimlar va tasdiqlanmagan siqish kabi xatoliklar ta’riflari.

## Bog‘liqliklar

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
