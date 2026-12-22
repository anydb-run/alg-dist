# memento_hash

MementoHash, një hash konsistent dhe unazë rrugëtimi nyjesh që mbështet migrimin minimal dhe rikuperimin e slot-ëve me parimin “i fundit që hyri, i pari që del”.

Një tabelë e lehtë për shënimet e zëvendësimit, e zgjeruar mbi JumpHash; kur ndonjë nyje shtohet ose hiqet, vetëm të dhënat e slot-ëve të prekura migrohen, pa pasur nevojë për një unazë nyjesh virtuale apo përdorim të madh memorie. Llojet e identifikuesve mbështesin në mënyrë origjinale kodimin dhe dekodimin binar `icode`, pa u mbështetur te `serde`.

## Shembull përdorimi

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Përdorni drejtpërdrejt JumpHash për t’i mapuar në 64 kovë.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash mbështet heqjen e çdo kove dhe rikuperimin me parimin “i fundit që hyri, i pari që del”.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing i mapon çelësat dhe fragmentet në çdo NodeId.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId dhe ShardId përdorin kodimin dhe dekodimin icode, pa asnjë varësi nga serde.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Përshkrimi i ndërfaqes

- `hash64`: funksion hash determinist 64-bitësh me farë, i pavarur nga platforma.
- `jump_hash` dhe `bucket_in`: funksione pa gjendje për ndarjen në kovë me JumpHash.
- `MementoHash`: motor hash që mbështet shtimin dhe heqjen e çdo slot-i, duke ruajtur monotoninë dhe migrimin minimal.
- `NodeRing`: unazë rrugëtimi e shpërndarë për çdo `NodeId` dhe `ShardId`.
- `NodeId` dhe `ShardId`: lloje identifikuesish për nyje dhe fragmente që zbatojnë `icode::Encode` dhe `icode::Decode`.
- `Error` dhe `Result`: mbulojnë gjendje gabimi si unazë bosh, numër i paligjshëm kovësh, nyje të dyfishta dhe mbipopullim indeksi.

## Varësi

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
