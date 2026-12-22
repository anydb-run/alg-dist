# memento_hash

Anel de enrutamento de nós e hashing consistente MementoHash con migración mínima e recuperación de ranuras por política de último en entrar, primeiro en saír.

Esténdese JumpHash cunha táboa lixeira de rexistros de substitución: cando calquera nó se conecta ou desconecta, só se migran os datos das ranuras afectadas, sen necesidade de aneis de nós virtuais nin de grandes consumos de memoria. Os tipos de identificador admiten de forma nativa a codificación e decodificación binaria `icode`, sen depender de `serde`.

## Exemplo de uso

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Mapea directamente a 64 cubos mediante JumpHash.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash permite retirar calquera cubo e recuperalo por política de último en entrar, primeiro en saír.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing mapea as claves e as particións a calquera NodeId.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId e ShardId usan codificación e decodificación icode, sen dependencia de serde.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Descrición das interfaces

- `hash64`: función de hash determinista de 64 bits con semente, compatible con varios sistemas operativos.
- `jump_hash` e `bucket_in`: funcións sen estado para asignar cubos mediante JumpHash.
- `MementoHash`: motor de hash que permite engadir ou eliminar calquera ranura mantendo a monotonicidade e unha migración mínima.
- `NodeRing`: anel de enrutamento distribuído orientado a calquera `NodeId` e `ShardId`.
- `NodeId` e `ShardId`: tipos de identificador de nó e partición que implementan `icode::Encode` e `icode::Decode`.
- `Error` e `Result`: abranguen estados de erro como aneis baleiros, número de cubos non válido, nós duplicados e desbordamento de índices.

## Dependencias

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
