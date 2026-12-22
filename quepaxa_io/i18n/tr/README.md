# quepaxa_io

G/Ç sürücüsü olmayan QuePaxa tanık grubu tek turlu konsensüs motoru.

Olay girdileri ve eylem çıktılarıyla ağ ve depolama katmanlarını ayırır; tercih edilen birincil düğüm çakışma yokken bir turda slot commit eder, düğüm yarışı veya bölüm kurtarmada otomatik olarak çok turlu rastgele öncelik yakınsamasına geri döner ve kalp atışı yakalama ile sıkıştırılmış anlık görüntü kurulumunu destekler.

## Kullanım Örneği

```rust
use core::error::Error as StdError;
use std::collections::VecDeque;

use ihash::{HashMap, HashMapExt};
use memento_hash::NodeId;
use quepaxa_io::{Action, ConsensusCfg, Envelope, Input, Replica, Slot};

fn main() -> Result<(), Box<dyn StdError>> {
  let member_li: Vec<NodeId> = (1..=5).map(NodeId).collect();
  let mut replica_map: HashMap<NodeId, Replica> = HashMap::with_capacity(member_li.len());

  // Tanık grubundaki her düğüm için replika durum makinesini başlatır.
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

  // Tercih edilen birincil düğüm, tek turlu hızlı yoldan iki komutu art arda commit eder.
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

  // Commit edilmiş slotların sıkıştırılmış anlık görüntüsünü oluşturur ve geçmiş günlükleri temizler.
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

## Arayüz Açıklaması

- `Replica`: G/Ç'siz tanık grubu replika durum makinesi; `Input` öğelerini `step` ile işler ve `Action` listesi döndürür, commit edilmiş slotları `compact_through` ile keser.
- `ConsensusCfg` ve `Snapshot`: Tanık grubu yapılandırma parametreleri ve geride kalan düğümlerin yakalaması için anlık görüntü tanımlayıcı yapısı.
- `Input` ve `Action`: Dış girdi olayları (ağ zarfı, mantıksal saat tikı, yerel öneri, anlık görüntü kurulumu) ve yürütülecek yan etkiler (paket gönderme, sırayla commit, anlık görüntü isteme).
- `Envelope` ve `Msg`: Düğümler arasında değiş tokuş edilen kayıt istekleri, kayıt yanıtları, karar bildirimleri, yakalama ve kalp atışı mesajları.
- `SlotProposer`, `Register` ve `Summary`: Tek slotlu öneri durum makinesi ve aralık özeti kaydedici uygulaması.
- `Slot`, `Step`, `ValueKey`, `Proposal` ve `PriorityRng`: Günlük slotu, mantıksal adım numarası, genel değer kimliği, önceliğe göre sıralanmış öneriler ve deterministik rastgele sayı üreteci.
- `ConsensusErr` ve `ConsensusResult`: Yapılandırma doğrulama, üye kümesi, yük üst sınırı, eski anlık görüntü ve commit edilmemiş sıkıştırma gibi hata tanımları.

## Bağımlılıklar

- [ihash](https://crates.io/crates/ihash)
- [memento_hash](https://crates.io/crates/memento_hash)
- [thiserror](https://crates.io/crates/thiserror)
