# memento_hash

MementoHash-konsista hasado kaj noda ruta ringo por minimuma migrado kaj LIFO-slotrestarigo.

Surbaze de JumpHash oni etendas malpezan anstataŭ-registrilon; kiam ajn nodo en- aŭ foriras, nur la datumoj en la tuŝitaj slotoj migras, sen bezono de virtuala nodo-ringo aŭ granda memoruzo. La identiga tipo nature subtenas binaran kodadon kaj malkodadon per `icode`, sen `serde`-dependeco.

## Uza ekzemplo

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Rekte uzu JumpHash por mapi al 64 ujoj.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash subtenas forigon de ajna ujo kaj LIFO-slotrestarigon.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing mapas ŝlosilojn kaj fragmentojn al ajna NodeId.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId kaj ShardId uzas icode por kodado kaj malkodo, sen serde-dependeco.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Interfaĉa priskribo

- `hash64`: transplatforma determinisma 64-bita hasa funkcio kun semo.
- `jump_hash` kaj `bucket_in`: senŝtataj JumpHash-ujigaj funkcioj.
- `MementoHash`: hasa motoro, kiu subtenas aldonon kaj forigon de ajna sloto, konservante monotonion kaj minimuman migradon.
- `NodeRing`: distribuita ruta ringo por ajnaj `NodeId` kaj `ShardId`.
- `NodeId` kaj `ShardId`: nodo- kaj fragment-identigilaj tipoj, kiuj efektivigas `icode::Encode` kaj `icode::Decode`.
- `Error` kaj `Result`: kovras erarstatojn k

## Dependoj

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
