# memento_hash

MementoHash, iaitu hash konsisten dan gelung penghalaan nod yang menyokong migrasi minimum serta pemulihan slot masuk-kemudian-keluar-dahulu.

Berdasarkan JumpHash, jadual rekod penggantian ringan dikembangkan; apabila mana-mana nod ditambah atau dialih keluar, hanya data slot terjejas yang dimigrasikan, tanpa memerlukan gelung nod maya dan penggunaan memori besar. Jenis pengecam menyokong pengekodan/penyahkodan binari `icode` secara asli, tanpa bergantung pada `serde`.

## Contoh penggunaan

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Gunakan JumpHash terus untuk memetakan kepada 64 tong.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash menyokong penyingkiran sebarang tong dan pemulihan masuk-kemudian-keluar-dahulu.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing memetakan kunci dan serpihan kepada mana-mana NodeId.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId dan ShardId menggunakan pengekodan/penyahkodan icode, tanpa kebergantungan pada serde.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Penerangan antara muka

- `hash64`: Fungsi hash 64-bit bersemen deterministik merentas platform.
- `jump_hash` dan `bucket_in`: Fungsi pembahagian tong JumpHash tanpa keadaan.
- `MementoHash`: Enjin hash yang menyokong penambahan dan pembuangan sebarang slot sambil mengekalkan sifat monotonik dan migrasi minimum.
- `NodeRing`: Gelung penghalaan teragih untuk sebarang `NodeId` dan `ShardId`.
- `NodeId` dan `ShardId`: Jenis pengecam nod dan serpihan yang melaksanakan `icode::Encode` dan `icode::Decode`.
- `Error` dan `Result`: Merangkumi keadaan ralat seperti gelung kosong, bilangan tong tidak sah, nod berulang dan limpahan indeks.

## Kebergantungan

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
