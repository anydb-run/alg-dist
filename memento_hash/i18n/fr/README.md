# memento_hash

MementoHash, un anneau de hachage cohérent et de routage de nœuds prenant en charge la migration minimale et la restauration des emplacements selon le principe du dernier entré, premier sorti.

Étant basé sur JumpHash, il étend une table d'enregistrements de remplacement légère. Lors de la mise hors ligne ou de la mise en service de n'importe quel nœud, seules les données des emplacements concernés sont migrées, sans anneau de nœuds virtuels ni consommation mémoire importante. Les types d'identifiants prennent nativement en charge le codage/décodage binaire `icode`, sans dépendre de `serde`.

## Exemple d'utilisation

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Utiliser directement JumpHash pour mapper vers 64 compartiments.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash prend en charge le retrait de n'importe quel compartiment et la restauration selon le principe du dernier entré, premier sorti.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing mappe les clés et les fragments vers n'importe quel NodeId.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId et ShardId utilisent le codage/décodage icode, sans dépendance à serde.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Description des interfaces

- `hash64` : fonction de hachage déterministe 64 bits avec graine, multiplateforme.
- `jump_hash` et `bucket_in` : fonctions de répartition JumpHash sans état.
- `MementoHash` : moteur de hachage prenant en charge l'ajout et la suppression de n'importe quel emplacement, tout en préservant la monotonicité et une migration minimale.
- `NodeRing` : anneau de routage distribué destiné à tout `NodeId` et `ShardId`.
- `NodeId` et `ShardId` : types d'identifiants de nœuds et de fragments implémentant `icode::Encode` et `icode::Decode`.
- `Error` et `Result` : couvrent les états d'erreur tels qu'un anneau vide, un nombre de compartiments invalide, des nœuds en double et un dépassement d'index.

## Dépendances

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
