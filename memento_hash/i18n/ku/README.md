# memento_hash

MementoHash, heşa yekgirtî û çerxa rêçûna nodan a ku koçkarîya herî kêm û vegerandina slotan bi rêya LIFO piştgirî dike.

Li ser bingeha JumpHash ve tabloya sivik a tomarkirina guherandinan hatiye berfirehkirin; dema her nodeyek tê xebitandin an rawestandin, tenê daneyên slotên bandorkirî tên koçkirin, bêyî pêdiviya bi çerxa nodên virtual û xerckirina bîra mezin. Tîpa nîşander bi xwezayî piştgirîya kodkirin û vekodkirina binary ya `icode` dike, ne girêdayî `serde` ye.

## Mînakên bikaranînê

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Bi JumpHash re rasterast li 64 kovkan nexşe bike.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash piştgirîya rakirina her kovkekê û vegerandina wê bi rêya LIFO dike.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing alîkar û parçeyan li her NodeIdekê nexşe dike.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId û ShardId bi icode tên kodkirin û vekodkirin, ne girêdayî serde ne.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Şîroveya navgînan

- `hash64`: fonksiyona heşkirina 64-bitî ya diyarker bi sem, li ser hemû platforman.
- `jump_hash` û `bucket_in`: fonksiyonên bê-dewlemend ên JumpHash ji bo dabeşkirina kovkan.
- `MementoHash`: motora heşkirinê ku zêdekirin û rakirina her slotekê piştgirî dike, û yekrengî û koçkarîya herî kêm diparêze.
- `NodeRing`: çerxa rêçûna belavkirî ji bo her `NodeId` û `ShardId`ê.
- `NodeId` û `ShardId`: tîpên nîşandera node û parçeyan ku `icode::Encode` û `icode::Decode` pêk tînin.
- `Error` û `Result`: rewşên xeletiyê yên wekî çerxa vala, hejmara kovkan a neqanûnî, nodeyên dubare û derbasbûna indeksê vedikole.

## Girêdayîbûn

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
