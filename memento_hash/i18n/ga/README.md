# memento_hash

Fáinne ródaithe nód agus hasheáil chomhsheasmhach MementoHash a thacaíonn le haistriú íosta agus le hathchóiriú sliotán deireadh-roimh-thús.

Leabhar taifead athsholáthair éadrom a leathnaítear ó JumpHash; nuair a théann nód ar líne nó as líne, ní aistrítear ach sonraí na sliotán a bhfuil tionchar acu, gan gá le fáinne nód fíorúil ná le huasáid mhór chuimhne. Tacaíonn an cineál comharthaíochta go dúchasach le heagrániú agus dí-eagrániú bíní `icode`, gan spleáchas ar `serde`.

## Sampla úsáide

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Úsáid JumpHash go díreach chun mapáil chuig 64 bachaí.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // Tacaíonn MementoHash le baint aon bhaicha agus le hathchóiriú deireadh-roimh-thús.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // Mapálann NodeRing eochairí agus sliotáin chuig aon NodeId.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // Úsáideann NodeId agus ShardId eagráiniú agus dí-eagráiniú icode, gan spleáchas ar serde.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Míniú ar chomhéadan

- `hash64`: feidhm hasheála cinntitheach 64-bit le síol, ilardánach.
- `jump_hash` agus `bucket_in`: feidhmeanna staidneasa JumpHash chun bachaí a dháileadh.
- `MementoHash`: innéal hasheála a thacaíonn le sliotán aonair a chur leis nó a bhaint, agus monatóireacht agus aistriú íosta á gcothabháil.
- `NodeRing`: fáinne ródaithe dáileacháin do aon `NodeId` agus `ShardId`.
- `NodeId` agus `ShardId`: cineálacha comharthaíochta nód agus sliotán a chomhlíonann `icode::Encode` agus `icode::Decode`.
- `Error` agus `Result`: clúdaíonn siad staid earráide amháil fáinne folamh, líon neamhdhlisteanach de bhachaí, nódanna iolracha, agus rósháinn innéacs.

## Spleáchais

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
