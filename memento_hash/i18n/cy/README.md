# memento_hash

MementoHash, hash cydgyfartal a chylch llywio nodau sy’n cefnogi’r symud lleiaf posibl ac adfer slotiau ar y drefn olaf i mewn, cyntaf allan.

Yn ymestyn o JumpHash i greu tabl cofnodion disodli ysgafn; pan fydd unrhyw nod yn dod ar-lein neu oddi ar-lein, dim ond data’r slotiau a effeithir sy’n cael eu symud, heb angen cylch nodau rhithwir na defnydd mawr o gof. Mae’r mathau adnabod yn cefnogi cyfatebu a dadgyfatebu binwrol `icode` yn frodorol, heb ddibynnu ar `serde`.

## Enghraifft defnydd

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Defnyddiwch JumpHash yn uniongyrchol i fapio i 64 bwced.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // Mae MementoHash yn cefnogi tynnu unrhyw fwced a’i adfer ar y drefn olaf i mewn, cyntaf allan.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // Mae NodeRing yn mapio allweddi a sglodion i unrhyw NodeId.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // Mae NodeId a ShardId yn defnyddio icode i gyfatebu a dadgyfatebu, heb ddibynnu ar serde.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Esboniad o’r rhyngwynebau

- `hash64`: ffwythiant hash 64-bit gyda had, yn bendant ar draws platfformau.
- `jump_hash` a `bucket_in`: ffwythiannau dosbarthu JumpHash heb gadw cyflwr.
- `MementoHash`: injan hash sy’n cefnogi ychwanegu a dileu unrhyw slot, gan gynnal monotonedd a’r symud lleiaf posibl.
- `NodeRing`: cylch llywio gwasgariadol ar gyfer unrhyw `NodeId` a `ShardId`.
- `NodeId` a `ShardId`: mathau adnabod nodau a sglodion sy’n gweithredu `icode::Encode` a `icode::Decode`.
- `Error` a `Result`: yn cwmpasu cyflyrau gwall fel cylch gwag, nifer annilys o fwcedau, nodau dyblyg a gorbwl mynegai.

## Dibyniaethau

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
