# memento_hash

A MementoHash konzisztens hashelési és csomópont-útválasztási gyűrűje, amely támogatja a minimális migrációt és a LIFO (legutoljára beléptek, elsőként távoznak) típusú réshelyreállítást.

JumpHash alapon kiterjesztett, könnyűsúlyú csere-nyilvántartást kínál: bármely csomópont be- vagy kikapcsolásakor csak az érintett rések adatait kell migrálni, virtuális csomópont-gyűrűre és nagy memóriafoglalkozásra nincs szükség. Az azonosítótípus natívan támogatja a `icode` bináris kódolását és dekódolását, `serde` függőség nélkül.

## Használati példa

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // A JumpHash közvetlenül 64 vödörre térképezi az adatokat.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // A MementoHash bármely vödör eltávolítását és LIFO-alapú helyreállítását támogatja.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // A NodeRing a kulcsokat és a részeket tetszőleges NodeId-hoz rendeli.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // A NodeId és a ShardId az icode kódlás- és dekódolásával működik, serde függőség nélkül.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Felületi ismertető

- `hash64`: platformfüggetlen, determinisztikus, maggal működő 64 bites hashfüggvény.
- `jump_hash` és `bucket_in`: állapotmentes JumpHash-vödörbeosztó függvények.
- `MementoHash`: hashmotor, amely bármely rés hozzáadását és eltávolítását támogatja, miközben megőrzi a monotonitást és minimalizálja a migrációt.
- `NodeRing`: elosztott útválasztó gyűrű tetszőleges `NodeId`-k és `ShardId`-k számára.
- `NodeId` és `ShardId`: olyan csomópont- és résazonosító típusok, amelyek az `icode::Encode` és az `icode::Decode` traitot valósítják meg.
- `Error` és `Result`: lefedik az üres gyűrű, az érvénytelen vödörszám, az ismétlődő csomópontok, az indextúlcsordulás és egyéb hibás állapotok esetét.

## Függőségek

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
