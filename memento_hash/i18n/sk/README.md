# memento_hash

MementoHash – konzistentné hasovanie a uzlový smerovací kruh podporujúce minimálnu migráciu a obnovenie slotov podľa princípu LIFO.

Na základe JumpHash je rozšírená ľahká tabuľka záznamov o nahradení. Pri pripojení alebo odpojení ľubovoľného uzla sa migrujú iba údaje v dotknutých slotoch, bez potreby virtuálneho uzlového kruhu a vysokej pamäťovej záťaže. Identifikačné typy natívne podporujú binárne kódovanie a dekódovanie `icode` bez závislosti od `serde`.

## Príklad použitia

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Priamo použite JumpHash na mapovanie do 64 kôšikov.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash podporuje odstránenie ľubovoľného kôšika a obnovenie podľa princípu LIFO.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing mapuje kľúče a fragmenty na ľubovoľný NodeId.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId a ShardId sa kódujú a dekódujú pomocou icode, bez závislosti od serde.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Popis rozhraní

- `hash64`: deterministická 64-bitová hashovacia funkcia s osivom, dostupná naprieč platformami.
- `jump_hash` a `bucket_in`: bezstavové funkcie JumpHash na rozdelenie do kôšikov.
- `MementoHash`: hashovací modul podporujúci pridávanie a odstraňovanie ľubovoľných slotov so zachovaním monotónnosti a minimálnej migrácie.
- `NodeRing`: distribuovaný smerovací kruh určený pre ľubovoľné `NodeId` a `ShardId`.
- `NodeId` a `ShardId`: typy identifikátorov uzlov a fragmentov implementujúce `icode::Encode` a `icode::Decode`.
- `Error` a `Result`: pokrývajú chybové stavy vrátane prázdneho kruhu, neplatného počtu kôšikov, duplicitných uzlov a prekročenia indexu.

## Závislosti

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
