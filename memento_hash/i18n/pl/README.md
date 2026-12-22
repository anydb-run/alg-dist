# memento_hash

MementoHash – spójne haszowanie i pierścień routingu węzłów z obsługą minimalnej migracji oraz przywracania slotów w kolejności LIFO.

Na bazie JumpHash rozszerzono o lekką tabelę zapisów zastępczych; przy dołączaniu lub odłączaniu dowolnego węzła migrowane są dane tylko z dotkniętych slotów, bez potrzeby stosowania pierścienia węzłów wirtualnych i dużego zużycia pamięci. Typ identyfikatora natywnie obsługuje binarne kodowanie i dekodowanie `icode`, bez zależności od `serde`.

## Przykład użycia

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Bezpośrednie mapowanie za pomocą JumpHash na 64 kubełki.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash obsługuje usuwanie dowolnych kubełków oraz przywracanie w kolejności LIFO.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing mapuje klucze i shardy na dowolne NodeId.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId i ShardId korzystają z kodowania i dekodowania icode, bez zależności od serde.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Opis interfejsu

- `hash64`: deterministyczna, 64-bitowa funkcja haszująca z ziarnem, działająca na różnych platformach.
- `jump_hash` i `bucket_in`: bezstanowe funkcje rozdziału do kubełków oparte na JumpHash.
- `MementoHash`: silnik haszujący obsługujący dodawanie i usuwanie dowolnych slotów przy zachowaniu monotoniczności i minimalnej migracji.
- `NodeRing`: rozproszony pierścień routingu przeznaczony dla dowolnych `NodeId` i `ShardId`.
- `NodeId` i `ShardId`: typy identyfikatorów węzłów i shardów implementujące `icode::Encode` oraz `icode::Decode`.
- `Error` i `Result`: obejmują stany błędów, takie jak pusty pierścień, nieprawidłowa liczba kubełków, powielone węzły i przepełnienie indeksu.

## Zależności

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
