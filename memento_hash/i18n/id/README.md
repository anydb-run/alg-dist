# memento_hash

MementoHash, yaitu konsistensi hashing dan cincin perutean node yang mendukung migrasi minimal serta pemulihan slot dengan prinsip *last-in, first-out*.

Berdasarkan JumpHash, dikembangkan tabel catatan penggantian yang ringan; saat node mana pun online atau offline, hanya data pada slot yang terpengaruh yang mengalami migrasi, tanpa memerlukan cincin node virtual atau penggunaan memori besar. Tipe pengidentifikasi secara native mendukung pengodean dan penguraian biner `icode`, tanpa bergantung pada `serde`.

## Contoh penggunaan

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Langsung gunakan JumpHash untuk memetakan ke 64 bucket.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash mendukung penghapusan bucket apa pun dan pemulihan dengan prinsip last-in, first-out.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing memetakan kunci dan shard ke NodeId apa pun.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId dan ShardId menggunakan pengodean dan penguraian icode, tanpa dependensi serde.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Deskripsi antarmuka

- `hash64`: Fungsi hashing deterministik 64-bit lintas platform yang menggunakan seed.
- `jump_hash` dan `bucket_in`: Fungsi pembagian bucket JumpHash tanpa status.
- `MementoHash`: Mesin hashing yang mendukung penambahan dan penghapusan slot apa pun, serta tetap menjaga monotonisitas dan migrasi minimal.
- `NodeRing`: Cincin perutean terdistribusi yang ditujukan untuk `NodeId` dan `ShardId` apa pun.
- `NodeId` dan `ShardId`: Tipe pengidentifikasi node dan shard yang mengimplementasikan `icode::Encode` dan `icode::Decode`.
- `Error` dan `Result`: Menangani berbagai kondisi kesalahan, seperti cincin kosong, jumlah bucket tidak valid, node duplikat, dan index overflow.

## Dependensi

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
