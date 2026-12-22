# memento_hash

न्यूनतम माइग्रेसन र LIFO स्लट पुनर्स्थापना समर्थन गर्ने MementoHash कन्सिस्टेन्सी ह्यासिङ र नोड रुटिङ रिङ।

JumpHash मा आधारित हल्का प्रतिस्थापन रेकर्ड तालिका; कुनै पनि नोड अनलाइन/अफलाइन हुँदा प्रभावित स्लटका डेटा मात्र माइग्रेट हुन्छन्, भर्चुअल नोड रिङ वा ठूलो मेमोरी खपत आवश्यक पर्दैन। पहिचान प्रकारले स्वदेशी रूपमा `icode` बाइनरी एन्कोडिङ/डिकोडिङ समर्थन गर्छ र `serde` मा निर्भर हुँदैन।

## प्रयोग उदाहरण

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // सिधै JumpHash प्रयोग गरेर 64 वटा बकेटमा म्याप गर्नुहोस्।
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash ले कुनै पनि बकेट हटाउने र LIFO पुनर्स्थापना समर्थन गर्छ।
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing ले कुञ्जी र शार्डलाई कुनै पनि NodeId मा म्याप गर्छ।
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId र ShardId ले icode एन्कोडिङ/डिकोडिङ प्रयोग गर्छन् र serde मा निर्भर हुँदैनन्।
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## इन्टरफेस विवरण

- `hash64`：क्रस-प्लेटफर्म नियतात्मक 64-बिट सीडयुक्त ह्यास फलन।
- `jump_hash` र `bucket_in`：अवस्थारहित JumpHash बकेटिङ फलनहरू।
- `MementoHash`：कुनै पनि स्लट थप्ने/हटाउने समर्थन गर्ने, एकदिशता र न्यूनतम माइग्रेसन कायम राख्ने ह्यास इन्जिन।
- `NodeRing`：कुनै पनि `NodeId` र `ShardId` का लागि डिजाइन गरिएको वितरित रुटिङ रिङ।
- `NodeId` र `ShardId`：`icode::Encode` र `icode::Decode` कार्यान्वयन गर्ने नोड तथा शार्ड पहिचान प्रकारहरू।
- `Error` र `Result`：खाली रिङ, अवैध बकेट सङ्ख्या, दोहोरिएका नोड र इन्डेक्स ओभरफ्लोलगायत त्रुटि अवस्थाहरू समेट्छन्।

## निर्भरताहरू

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
