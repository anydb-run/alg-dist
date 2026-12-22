# memento_hash

MementoHash-konsistenter Hashing-Algorithmus und Knoten-Routing-Ring mit Unterstützung für minimale Migrationen und LIFO-Slot-Wiederherstellung.

Auf JumpHash aufbauend wird eine leichtgewichtige Ersatz-Datensatztabelle erweitert. Beim Hinzufügen oder Entfernen beliebiger Knoten werden nur die Daten der betroffenen Slots migriert – ohne virtuellen Knotenring und hohen Speicherverbrauch. Der Bezeichnertyp unterstützt nativ die binäre Kodierung und Dekodierung mit `icode` und ist nicht von `serde` abhängig.

## Anwendungsbeispiel

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Direkt mit JumpHash auf 64 Buckets abbilden.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash unterstützt das Entfernen beliebiger Buckets und die Wiederherstellung im LIFO-Verfahren.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing bildet Schlüssel und Shards auf beliebige NodeId ab.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId und ShardId werden mit icode kodiert und dekodiert, ohne Abhängigkeit von serde.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Schnittstellenbeschreibung

- `hash64`: Plattformübergreifende, deterministische 64-Bit-Hashfunktion mit Seed.
- `jump_hash` und `bucket_in`: Zustandslose JumpHash-Funktionen zur Bucket-Zuweisung.
- `MementoHash`: Hash-Engine, die das Hinzufügen und Entfernen beliebiger Slots unterstützt und dabei Monotonie sowie minimale Migrationen gewährleistet.
- `NodeRing`: Verteilter Routing-Ring für beliebige `NodeId` und `ShardId`.
- `NodeId` und `ShardId`: Bezeichnertypen für Knoten und Shards, die `icode::Encode` und `icode::Decode` implementieren.
- `Error` und `Result`: Decken Fehlerzustände wie leere Ringe, ungültige Bucket-Anzahlen, doppelte Knoten und Indexüberläufe ab.

## Abhängigkeiten

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
