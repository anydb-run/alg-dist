# memento_hash

අවම සංක්‍රමණය සහ පසුගාමී-පළමු-පිටවීම ස්ලොට් ප්‍රතිස්ථාපනය සඳහා සහාය දක්වන MementoHash එකඟතා හැෂිං සහ නෝඩ් මාර්ගගත කිරීමේ වළල්ල.

JumpHash මත පදනම්ව සැහැල්ලු ප්‍රතිස්ථාපන වාර්තා වගුවක් විස්තාරණය කරයි. ඕනෑම නෝඩයක් සබැඳියට එක් වන හෝ සබැඳියෙන් ඉවත් වන විට, බලපෑමට ලක්වන ස්ලොට්වල දත්ත පමණක් සංක්‍රමණය වන අතර, වර්ථා නෝඩ් වළල්ලක් හෝ විශාල මතක භාවිතයක් අවශ්‍ය නොවේ. අනන්‍යතා වර්ගය ස්වදේශීයව `icode` ද්විමය කේතනය/විකේතනයට සහාය දක්වන අතර `serde` මත රඳා නොපවතී.

## භාවිත උදාහරණය

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // JumpHash සෘජුවම බාල්ටි 64කට සිතියම්ගත කරන්න.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash ඕනෑම බාල්ටියක් ඉවත් කිරීමට සහ පසුගාමී-පළමු-පිටවීම ප්‍රතිස්ථාපනයට සහාය දක්වයි.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing යතුරු සහ ෂාඩ් ඕනෑම NodeId එකකට සිතියම්ගත කරයි.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId සහ ShardId සඳහා icode කේතනය/විකේතනය භාවිත වන අතර serde මත රඳා නොපවතී.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## අතුරුමුහුණත් පැහැදිලි කිරීම

- `hash64`：ප්ලේට්‌ෆෝම්-ස්වාධීන, නියතිමය 64-බිටු බීජ සහිත හැෂි ශ්‍රිතයක්.
- `jump_hash` සහ `bucket_in`：අවස්ථා රහිත JumpHash බාල්ටිකරණ ශ්‍රිත.
- `MementoHash`：ඕනෑම ස්ලොටයක් එක් කිරීම හෝ ඉවත් කිරීමට සහාය දක්වන අතර ඒකාකාරී බව සහ අවම සංක්‍රමණය පවත්වාගන්නා හැෂි එන්ජිමක්.
- `NodeRing`：ඕනෑම `NodeId` සහ `ShardId` සඳහා වූ ව්‍යාප්ත මාර්ගගත කිරීමේ වළල්ලක්.
- `NodeId` සහ `ShardId`：`icode::Encode` සහ `icode::Decode` ක්‍රියාත්මක කරන නෝඩ් හා ෂාඩ් අනන්‍යතා වර්ග.
- `Error` සහ `Result`：හිස් වළල්ලක්, අනුමත නොවන බාල්ටි සංඛ්‍යාවක්, පුනරාවර්තිත නෝඩ් සහ දර්ශක ඕවර්ෆ්ලෝ වැනි දෝෂ තත්ත්ව ආවරණය කරයි.

## යැපීම්

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
