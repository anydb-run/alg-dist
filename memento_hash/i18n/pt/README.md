# memento_hash

MementoHash, hashing consistente e anel de roteamento de nós com migração mínima e recuperação de slots no estilo LIFO.

Com base no JumpHash, expande-se uma tabela de registro de substituição leve. Quando qualquer nó entra ou sai, apenas os dados dos slots afetados são migrados, sem necessidade de um anel de nós virtuais ou de grande consumo de memória. O tipo de identificador suporta nativamente a codificação/decodificação binária `icode`, sem dependência de `serde`.

## Exemplo de uso

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Mapeia diretamente para 64 buckets usando JumpHash.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // O MementoHash suporta a remoção de quaisquer buckets e a recuperação no estilo LIFO.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // O NodeRing mapeia chaves e fragmentos para qualquer NodeId.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId e ShardId usam codificação/decodificação icode, sem dependência de serde.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Descrição das interfaces

- `hash64`: Função de hash determinística de 64 bits com semente, multiplataforma.
- `jump_hash` e `bucket_in`: Funções de particionamento JumpHash sem estado.
- `MementoHash`: Motor de hashing que suporta a adição e remoção de quaisquer slots, mantendo a monotonicidade e a migração mínima.
- `NodeRing`: Anel de roteamento distribuído para quaisquer `NodeId` e `ShardId`.
- `NodeId` e `ShardId`: Tipos de identificador de nó e fragmento que implementam `icode::Encode` e `icode::Decode`.
- `Error` e `Result`: Cobrem estados de erro como anel vazio, número inválido de buckets, nós duplicados e overflow de índice.

## Dependências

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
