# memento_hash

Hashing consistent MementoHash și inel de rutare a nodurilor, cu suport pentru migrare minimă și recuperarea sloturilor în ordine LIFO.

Pe baza JumpHash se extinde un tabel ușor de înregistrări de înlocuire; la conectarea sau deconectarea oricărui nod, doar datele din sloturile afectate sunt migrate, fără a fi nevoie de inele de noduri virtuale sau de o consumare mare de memorie. Tipul de identificator suportă nativ codificarea/decodificarea binară `icode`, fără a depinde de `serde`.

## Exemplu de utilizare

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Mapare directă cu JumpHash la 64 de bucket-uri.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash suportă eliminarea oricărui bucket și recuperarea în ordine LIFO.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing mapează cheile și shard-urile la orice NodeId.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId și ShardId folosesc codificarea/decodificarea icode, fără dependență de serde.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Descrierea interfețelor

- `hash64`: funcție de hashing deterministă pe 64 de biți, cu sămânță, independentă de platformă.
- `jump_hash` și `bucket_in`: funcții stateless de partiționare JumpHash în bucket-uri.
- `MementoHash`: motor de hashing care suportă adăugarea și ștergerea oricărui slot, păstrând monotonia și migrarea minimă.
- `NodeRing`: inel de rutare distribuit pentru orice `NodeId` și `ShardId`.
- `NodeId` și `ShardId`: tipuri de identificator de nod și de shard care implementează `icode::Encode` și `icode::Decode`.
- `Error` și `Result`: acoperă stări de eroare precum inel gol, număr invalid de bucket-uri, noduri duplicate și depășire de index.

## Dependențe

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
