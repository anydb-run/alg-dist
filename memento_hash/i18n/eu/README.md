# memento_hash

MementoHash konistentzia-hashea eta nodoen bideratze-eraztuna; minimizazio-migrazioa eta azken sartu-lehen irten (LIFO) sloten berreskuratzea onartzen ditu.

JumpHash-en gainean oinarritutako ordezkapen-erregistro-taula arina; edozein nodo sartu edo atera denean, kaltetutako slotetako datuak baino ez dira migratzen, nodo birtualeko eraztunik eta memoria-erabilera handirik behar gabe. Identifikatzaile motak jatorrizko `icode` binario-kodetzea eta -deskodetzea jaso dute, `serde`-ren mendekotasunik gabe.

## Erabilera-adibidea

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Erabili zuzenean JumpHash 64 ontzira mapatzeko.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash-ek edozein ontzi kentzea eta azken sartu-lehen irten (LIFO) berreraikuntza onartzen ditu.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing-ek giltzak eta fragmentuak edozein NodeId-etara mapatzen ditu.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId eta ShardId identifikatzaileek icode kodetzea eta deskodetzea erabiltzen dute, serde mendekotasunik gabe.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Interfazeen deskribapena

- `hash64`: plataformarteko determinista 64 biteko hash-funtzioa, hazia erabiliz.
- `jump_hash` eta `bucket_in`: estaturik gabeko JumpHash ontziratze-funtzioak.
- `MementoHash`: edozein slot gehitu edo kendu ahal duen hash-motorra, monotonotasuna eta minimizazio-migrazioa mantenduz.
- `NodeRing`: edozein `NodeId` eta `ShardId`-retarako bideratze-eraztun banatua.
- `NodeId` eta `ShardId`: `icode::Encode` eta `icode::Decode` inplementatzen dituzten nodo- eta fragmentu-identifikatzaileen motak.
- `Error` eta `Result`: eraztun hutsa, ontzi-kopuru baliogabea, nodo bikoitza eta indize-gehiegizko erabilera bezalako errorea-egoerak hartzen dituzte.

## Mendekotasunak

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
