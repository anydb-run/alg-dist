# memento_hash

MementoHash, un hashing coerente e un anello di routing dei nodi che supportano la migrazione minima e il ripristino LIFO degli slot.

Estende JumpHash in una tabella di registrazione sostitutiva leggera: quando un nodo viene aggiunto o rimosso, vengono migrati solo i dati degli slot interessati, senza necessità di un anello di nodi virtuali né di un elevato consumo di memoria. Il tipo di identificatore supporta nativamente la codifica/decodifica binaria `icode`, senza dipendere da `serde`.

## Esempio di utilizzo

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Mappa direttamente a 64 bucket tramite JumpHash.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash supporta la rimozione di qualsiasi bucket e il ripristino LIFO.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing mappa le chiavi e le partizioni a un qualsiasi NodeId.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId e ShardId utilizzano la codifica/decodifica icode, senza dipendenze da serde.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Descrizione delle interfacce

- `hash64`: funzione di hashing deterministica a 64 bit con seme, multi-piattaforma.
- `jump_hash` e `bucket_in`: funzioni di partizionamento JumpHash senza stato.
- `MementoHash`: motore di hashing che supporta l'aggiunta e la rimozione di qualsiasi slot, mantenendo la monotonicità e la migrazione minima.
- `NodeRing`: anello di routing distribuito per qualsiasi `NodeId` e `ShardId`.
- `NodeId` e `ShardId`: tipi di identificatore per nodi e partizioni che implementano `icode::Encode` e `icode::Decode`.
- `Error` e `Result`: gestiscono stati di errore come anello vuoto, numero di bucket non valido, nodi duplicati e overflow dell'indice.

## Dipendenze

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
