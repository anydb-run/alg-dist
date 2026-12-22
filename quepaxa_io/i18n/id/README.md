# quepaxa_io

Mesin konsensus satu putaran QuePaxa untuk grup saksi tanpa driver IO.

Memisahkan lapisan jaringan dan penyimpanan melalui input peristiwa dan output tindakan; node utama pilihan dapat mengirimkan slot dalam satu putaran saat tidak ada konflik, serta otomatis beralih ke konvergensi prioritas acak multi-putaran saat terjadi persaingan antarnode atau pemulihan partisi, dan mendukung penyesuaian heartbeat serta pemasangan snapshot terkompresi.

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

  // Inisialisasi mesin status replika untuk setiap node dalam grup saksi.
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

  // Node utama pilihan mengirimkan dua perintah secara berurutan melalui jalur cepat satu putaran.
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

  // Buat snapshot terkompresi untuk slot yang telah dikirim dan bersihkan log historis.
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

## Deskripsi antarmuka

- `Replica`: Mesin status replika grup saksi tanpa IO, memproses `Input` melalui `step` dan mengembalikan daftar `Action`, serta memotong slot yang telah dikirim melalui `compact_through`.
- `ConsensusCfg` dan `Snapshot`: Parameter konfigurasi grup saksi serta struktur deskripsi snapshot untuk penyesuaian node yang tertinggal.
- `Input` dan `Action`: Peristiwa input eksternal (amplop jaringan, detak jam logis, proposal lokal, pemasangan snapshot) dan efek samping yang perlu dieksekusi (pengiriman paket, pengiriman berurutan, permintaan snapshot).
- `Envelope` dan `Msg`: Pesan yang dipertukarkan antarnode, termasuk permintaan rekaman, respons rekaman, pemberitahuan resolusi, penyesuaian, dan heartbeat.
- `SlotProposer`, `Register`, dan `Summary`: Implementasi mesin status proposal satu slot serta pencatat ringkasan interval.
- `Slot`, `Step`, `ValueKey`, `Proposal`, dan `PriorityRng`: Slot log, nomor langkah logis, pengidentifikasi nilai global, proposal yang diurutkan berdasarkan prioritas, serta generator bilangan acak deterministik.
- `ConsensusErr` dan `ConsensusResult`: Definisi kesalahan untuk validasi konfigurasi, himpunan anggota, batas atas muatan, snapshot kedaluwarsa, dan kompresi yang belum dikirim.

## Dependensi

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
