# memento_hash

MementoHash ya hashi thabiti na pete ya uelekezaji wa nodi inayounga mkono uhamishaji mdogo na urejeshaji wa nafasi kwa kanuni ya mwisho kuingia kwanza kutoka.

Kwa kupanua JumpHash, kumeundwa jedwali jepesi la rekodi za uingizwaji; nodi yoyote inapoingia au kutoka mtandaoni, data ya nafasi zilizoathiriwa pekee ndiyo huhamishwa, bila kuhitaji pete ya nodi pepe au matumizi makubwa ya kumbukumbu. Aina za vitambulisho zinaunga mkono asili usimbaji na ufasiri wa binary wa `icode`, bila kutegemea `serde`.

## Mfano wa matumizi

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Tumia JumpHash moja kwa moja kupanga kwenye ndoo 64.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash inaunga mkono kuondoa ndoo yoyote na urejeshaji wa mwisho kuingia kwanza kutoka.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing huweka ramani ya funguo na vipande kwenye NodeId yoyote.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId na ShardId hutumia usimbaji na ufasiri wa icode, bila utegemezi wa serde.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Maelezo ya kiolesura

- `hash64`: fanksheni ya hashi ya biti 64 yenye mbegu, inayotoa matokeo thabiti kwenye majukwaa yote.
- `jump_hash` na `bucket_in`: fanksheni za kugawa ndoo za JumpHash zisizo na hali.
- `MementoHash`: injini ya hashi inayounga mkono kuongeza na kuondoa nafasi yoyote huku ikidumisha monotonia na uhamishaji mdogo.
- `NodeRing`: pete ya uelekezaji iliyosambazwa inayolenga `NodeId` na `ShardId` yoyote.
- `NodeId` na `ShardId`: aina za vitambulisho vya nodi na vipande vinavyotekeleza `icode::Encode` na `icode::Decode`.
- `Error` na `Result`: hujumuisha hali za makosa kama vile pete tupu, idadi batili ya ndoo, nodi zinazorudiwa na kuzidi kwa faharisi.

## Utegemezi

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
