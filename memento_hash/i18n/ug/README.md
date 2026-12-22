# memento_hash

ئەڭ ئاز يۆتكىلىشنى ۋە ئاخىرىدا كىرگەننى ئالدىن ئەسلىگە كەلتۈرۈش ئورۇنلىرىنى قوللايدىغان MementoHash مۇقىم ھېش ۋە تۈگۈن يوللاش ھالقىسى.

JumpHash ئاساسىدا يېنىك ئالماشتۇرۇش خاتىرىسى جەدۋىلىنى كېڭەيتىپ چىقىرىدۇ، ھەر قانداق تۈگۈن تورغا كىرگەندە ياكى توردىن چىققاندا پەقەت تەسىرلەنگەن ئورۇنلارنىڭ سانلىق مەلۇماتلىرىلا يۆتكىلىدۇ، ئۈنۈملۈك تۈگۈن ھالقىسى ۋە چوڭ ئىچكى ساقلىغۇچ ئىشلىتىش زۆرۈرىيىتى يوق. بەلگە تىپى ئەسلىدىن `icode` ئىككىلىك كودلاش ۋە كود ئېچىشنى قوللايدۇ، `serde` غا تايانمايدۇ.

## ئىشلىتىش مىسالى

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // JumpHash نى بىۋاسىتە 64 دانە باكېتقا ماسلاشتۇرۇڭ.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash ھەر قانداق باكېتنى ئېلىۋېتىشنى ۋە ئاخىرىدا كىرگەننى ئالدىن ئەسلىگە كەلتۈرۈشنى قوللايدۇ.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing ئاچقۇچ ۋە بۆلەكلەرنى ھەر قانداق NodeId غا ماسلاشتۇرىدۇ.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId ۋە ShardId icode ئارقىلىق كودلىنىدۇ ۋە كود ئېچىلىدۇ، serde غا تايانمايدۇ.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## ئىنتېرفېيس چۈشەندۈرۈشى

- `hash64`：كۆپ سۇپىدا ئېنىق نەتىجە بېرىدىغان، 64 بىتلىق سېدلىق ھېش فۇنكسىيەسى.
- `jump_hash` ۋە `bucket_in`：ھالەت ساقلىمايدىغان JumpHash باكېتلاش فۇنكسىيەسى.
- `MementoHash`：ھەر قانداق ئورۇننى قوشۇش ۋە ئۆچۈرۈشنى قوللايدىغان، مونوتونلۇقنى ۋە ئەڭ ئاز يۆتكىلىشنى ساقلايدىغان ھېش ماتورى.
- `NodeRing`：ھەر قانداق `NodeId` ۋە `ShardId` غا قارىتىلغان تارقالغان يوللاش ھالقىسى.
- `NodeId` ۋە `ShardId`：`icode::Encode` ۋە `icode::Decode` نى ئەمەلگە ئاشۇرىدىغان تۈگۈن ۋە بۆلەك بەلگە تىپلىرى.
- `Error` ۋە `Result`：بوش ھالقا، ئىناۋەتسىز باكېت سانى، تەكرار تۈگۈن ۋە ئىندېكس ئېشىپ كېتىش قاتارلىق خاتالىق ھالەتلىرىنى قاپلايدۇ.

## تايانچلىق

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
