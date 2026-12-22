# memento_hash

MementoHash: consistencia de hashing y anillo de enrutamiento de nodos con migración mínima y recuperación de ranuras en orden LIFO.

Basado en JumpHash, extiende una tabla de registros de reemplazo ligera. Al conectar o desconectar cualquier nodo, solo se migran los datos de las ranuras afectadas, sin anillo de nodos virtuales ni gran consumo de memoria. Los tipos de identificador admiten de forma nativa la codificación y decodificación binaria `icode`, sin depender de `serde`.

## Ejemplo de uso

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Mapea directamente a 64 cubos usando JumpHash.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash permite eliminar cualquier cubo y recuperarlo en orden LIFO.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing mapea claves y particiones a cualquier NodeId.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId y ShardId usan codificación/decodificación icode, sin dependencias de serde.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Descripción de las interfaces

- `hash64`: función de hash determinista de 64 bits con semilla, multiplataforma.
- `jump_hash` y `bucket_in`: funciones sin estado para asignar a cubos mediante JumpHash.
- `MementoHash`: motor de hashing que permite añadir o eliminar cualquier ranura, manteniendo la monotonicidad y minimizando la migración.
- `NodeRing`: anillo de enrutamiento distribuido orientado a cualquier `NodeId` y `ShardId`.
- `NodeId` y `ShardId`: tipos de identificador de nodos y particiones que implementan `icode::Encode` y `icode::Decode`.
- `Error` y `Result`: cubren estados de error como anillo vacío, número de cubos inválido, nodos duplicados y desbordamiento de índice.

## Dependencias

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
