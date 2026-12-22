# quepaxa_io

Enjin konsensus satu pusingan kumpulan saksi QuePaxa tanpa pemacu IO.

Melalui input peristiwa dan output tindakan, lapisan rangkaian dan storan dinyahgandingkan; nod utama pilihan menyerahkan slot dalam satu pusingan apabila tiada konflik, dan secara automatik beralih kepada penumpuan keutamaan rawak berbilang pusingan apabila nod bersaing atau pemulihan partition berlaku, serta menyokong pengejaran denyutan jantung dan pemasangan tangkapan skrin termampat.

## Contoh penggunaan

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Mulakan mesin keadaan replika untuk setiap nod kumpulan saksi.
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

  // Nod utama pilihan menyerahkan dua arahan berturut-turut melalui laluan pantas satu pusingan.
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

  // Jana tangkapan skrin termampat bagi slot yang telah diserahkan dan bersihkan log sejarah.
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

## Penerangan antara muka

- `Replica`: Mesin keadaan replika kumpulan saksi tanpa IO, memproses `Input` melalui `step` dan mengembalikan senarai `Action`, serta memangkas slot yang telah diserahkan melalui `compact_through`.
- `ConsensusCfg` dan `Snapshot`: Parameter konfigurasi kumpulan saksi dan struktur deskripsi tangkapan skrin untuk pengejaran nod yang ketinggalan.
- `Input` dan `Action`: Peristiwa input luaran (sampul rangkaian, detik jam logik, cadangan tempatan, pemasangan tangkapan skrin) dan kesan sampingan yang perlu dilaksanakan (menghantar paket, menyerahkan mengikut urutan, meminta tangkapan skrin).
- `Envelope` dan `Msg`: Mesej yang dipertukarkan antara nod: permintaan rekod, respons rekod, pemberitahuan keputusan, pengejaran dan denyutan jantung.
- `SlotProposer`, `Register` dan `Summary`: Pelaksanaan mesin keadaan cadangan slot tunggal dan perekod ringkasan selang.
- `Slot`, `Step`, `ValueKey`, `Proposal` dan `PriorityRng`: Slot log, nombor langkah logik, pengenal pasti nilai global, cadangan yang disusun mengikut keutamaan dan penjana nombor rawak deterministik.
- `ConsensusErr` dan `ConsensusResult`: Definisi ralat seperti pengesahan konfigurasi, set ahli, had beban, tangkapan skrin tamat tempoh dan pemampatan yang belum diserahkan.

## Kebergantungan

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
