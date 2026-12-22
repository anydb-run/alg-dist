# memento_hash

MementoHash – konzistentní hasování a směrovací kruh uzlů s podporou minimální migrace a obnovy slotů podle principu LIFO.

Rozšíření JumpHash o lehkou tabulku záznamů o náhradě: při připojení či odpojení libovolného uzlu se migrují pouze data v dotčených slotách, bez potřeby kruhu virtuálních uzlů a velké paměťové náročnosti. Typy identifikátorů nativně podporují binární kódování a dekódování pomocí `icode`, bez závislosti na `serde`.

## Příklad použití

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Přímé mapování pomocí JumpHash do 64 kbelíků.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash podporuje odebírání libovolného kbelíku a obnovu podle principu LIFO.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing mapuje klíče a shardy na libovolný NodeId.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId a ShardId se kódují a dekódují pomocí icode, bez závislosti na serde.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Popis rozhraní

- `hash64`: deterministická 64bitová hashovací funkce s osivem, fungující napříč platformami.
- `jump_hash` a `bucket_in`: bezstavové funkce pro rozdělování do kbelíků pomocí JumpHash.
- `MementoHash`: hashovací mechanismus podporující přidávání a odebírání libovolných slotů při zachování monotónnosti a minimální migrace.
- `NodeRing`: distribuční směrovací kruh pro libovolné `NodeId` a `ShardId`.
- `NodeId` a `ShardId`: typy identifikátorů uzlů a shardů implementující `icode::Encode` a `icode::Decode`.
- `Error` a `Result`: pokrývají chybové stavy jako prázdný kruh, neplatný počet kbelíků, duplicitní uzly a přetečení indexu.

## Závislosti

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
