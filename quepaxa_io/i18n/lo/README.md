# quepaxa_io

ເຄື່ອງຈັກສັນຍະລັກເປັນລັກສະນະໜຶ່ງຮອບ QuePaxa ສຳລັບກຸ່ມພິສູດ ທີ່ບໍ່ມີໄດຣເວີ IO.

ແຍກຊັ້ນເຄືອຂ່າຍ ແລະ ຊັ້ນຈັດເກັບຂໍ້ມູນອອກຈາກກັນ ໂດຍຜ່ານການເຂົ້າຂໍ້ມູນແບບເຫດການ ແລະ ການອອກແບບການກະທຳ. ເນໂດເດໜ້າຫນ້າທິດຈະສົ່ງຜ່ານຊ່ອງເວລາໃນໜຶ່ງຮອບ ເມື່ອບໍ່ມີການຂັດກັນ. ເມື່ອເນໂດເດແຂ່ງຂັນກັນ ຫຼື ການແບ່ງສ່ວນຖືກກູ້ຄືນ ຈະກັບໄປໃຊ້ການຫາຈຸດລວມຫຼາຍຮອບດ້ວຍຄວາມສຳຄັນແບບສຸ່ມ ໂດຍອັດຕະໂນມັດ ແລະ ຮອງຮັບການຕາມຫຼັງຜ່ານສັນຍານໃຈ ແລະ ການຕິດຕັ້ງຮູບຖ່າຍຄັດທີ່ຖືກບີບອັດ.

## ຕົວຢ່າງການໃຊ້ງານ

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // ລ່ວງໜ້າເລີ່ມຕົ້ນເຄື່ອງຈັກສະຖານະສຳລັບແຕ່ລະເນໂດເດໃນກຸ່ມພິສູດ.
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

  // ເນໂດເດໜ້າຫນ້າທິດສົ່ງຜ່ານຄຳສັ່ງສອງຄຳຢ່າງຕໍ່ເນື່ອງຜ່ານເສັ້ນທາງໄວແບບໜຶ່ງຮອບ.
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

  // ສ້າງຮູບຖ່າຍຄັດທີ່ຖືກບີບອັດຂອງຊ່ອງເວລາທີ່ສົ່ງຜ່ານແລ້ວ ແລະ ລຶບບັນທຶກເກົ່າ.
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

## ຄຳອະທິບາຍອິນເຕີເຟດ

- `Replica`: ເຄື່ອງຈັກສະຖານະສຳລັບສ່ວນຂອງກຸ່ມພິສູດທີ່ບໍ່ມີ IO ປະມວນຜົນ `Input` ຜ່ານ `step` ແລະ ສົ່ງຄືນລາຍການ `Action` ຕັດຊ່ອງເວລາທີ່ສົ່ງຜ່ານແລ້ວດ້ວຍ `compact_through`.
- `ConsensusCfg` ແລະ `Snapshot`: ຄ່າກຳນົດຂອງກຸ່ມພິສູດ ແລະ ໂຄງສ້າງອະທິບາຍຮູບຖ່າຍຄັດສຳລັບເນໂດເດທີ່ຕາກວ່າ.
- `Input` ແລະ `Action`: ເຫດການອິນພຸດຈາກພາຍນອກ (ຊອງເຄືອຂ່າຍ, ສັນຍານເວລາທາກົນ, ຂໍ້ສະເໜີຈາກພາຍໃນ, ການຕິດຕັ້ງຮູບຖ່າຍຄັດ) ແລະ ຜົນຂ້າງຄຽງທີ່ຕ້ອງດຳເນີນ (ສົ່ງແພັກເກັດ, ສົ່ງຜ່ານຕາມລຳດັບ, ຂໍຮູບຖ່າຍຄັດ).
- `Envelope` ແລະ `Msg`: ຂໍ້ຄວາມທີ່ແລກປ່ຽນລະຫວ່າງເນໂດເດ ລວມມີການບັນທຶກຄຳຮ້ອງຂໍ, �
- `SlotProposer`、`Register` ແລະ `Summary`: ການດຳເນີນງານໂມງສະຖານະສະໄລດ໌ດຽວ ແລະ ຕົວບັນທຶກສະຫຼຸບຊ່ວງ.
- `Slot`、`Step`、`ValueKey`、`Proposal` ແລະ `PriorityRng`: ສະໄລດ໌ບັນທຶກ, ໝາຍເລກຂັ້ນຕອນໂລຈິກ, ຕົວລະບຸຄ່າລະດັບທົ່ວໄປ, ຂໍ້ສະເໜີທີ່ຈັດລຽງຕາມຄວາມສຳຄັນ ແລະ ຕົວສ້າງຕົວເລກສຸ່ມແບບກຳນົດໄດ້.
- `ConsensusErr` ແລະ `ConsensusResult`: ຂໍ້ກຳນົດຂໍ້ຜິດພາດກ່ຽວກັບການກວດສອບການຕັ້ງຄ່າ, ຊຸດສະມາຊິກ, ຂີດໜາແໜ້ນ, ສະແນບຊອດທີ່ໝົດກຳນົດ ແລະ ການບີບອັດທີ່ຍັງບໍ່ໄດ້ສົ່ງ.

## ສິ່ງທີ່ຕ້ອງອາໄສ

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
