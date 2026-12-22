# memento_hash

MementoHash, hash cunbhalach agus cearcall ruitheadair nòdan a tha a’ toirt taic do ghluasad as lugha agus ath-bheothachadh slotan le modh "last-in, first-out".

Stèidhichte air JumpHash, leudaichear e gu clàr atharrachaidh aotrom; nuair a thèid nòd sam bith air-loidhne no far-loidhne, chan eil ach dàta nan slotan a tha fo bhuaidh ga ghluasad, gun fheum air cearcall nòdan fìor-riaghailteach no caitheamh mòr cuimhne. Tha seòrsaichean comharraich a’ toirt taic thùsail do dh’èideadh is de-chòdachadh binnearach `icode`, gun eisimeileachd air `serde`.

## Eisimpleir cleachdaidh

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Cleachd JumpHash gu dìreach gus mapadh gu 64 bhuc.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // Tha MementoHash a’ toirt taic do ghearradh às slotan sam bith agus ath-bheothachadh le modh "last-in, first-out".
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // Bidh NodeRing a’ mapadh iuchraichean agus sgaoilidhean gu NodeId sam bith.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // Tha NodeId agus ShardId a’ cleachdadh icode airson èidigh is de-chòdachadh, gun eisimeileachd air serde.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Mìneachadh nan eadar-aghaidhean

- `hash64`: gnìomh hash cinnteach 64-bit le sìol, ioma-àrd-ùrlar.
- `jump_hash` agus `bucket_in`: gnìomhan JumpHash gun staid airson bucan a sgaradh.
- `MementoHash`: einnsean hash a tha a’ toirt taic do shlotan sam bith a chur ris no a ghearradh às, agus a’ cumail ri monotonachd is gluasad as lugha.
- `NodeRing`: cearcall ruitheadair sgaoilte airson `NodeId` agus `ShardId` sam bith.
- `NodeId` agus `ShardId`: seòrsaichean comharraich nòdan is sgaoilidhean a tha a’ coileanadh `icode::Encode` agus `icode::Decode`.
- `Error` agus `Result`: a’ còmhdach staid mhearachdan leithid cearcall falamh, àireamh dhì-dhligheach de bhucan, nòdan dùblach agus thar-sreap clàr-amais.

## Eisimeileachdan

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
