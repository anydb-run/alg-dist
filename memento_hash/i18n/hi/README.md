# memento_hash

न्यूनतम माइग्रेशन और लिफ़ो (LIFO) स्लॉट पुनर्प्राप्ति का समर्थन करने वाला MementoHash कंसिस्टेंट हैशिंग और नोड रूटिंग रिंग।

JumpHash पर आधारित एक हल्की रिप्लेसमेंट रिकॉर्ड तालिका का विस्तार; किसी भी नोड के ऑनलाइन/ऑफ़लाइन होने पर केवल प्रभावित स्लॉट का डेटा ही माइग्रेट होता है, जिससे वर्चुअल नोड रिंग और अधिक मेमोरी उपयोग की आवश्यकता नहीं होती। पहचानकर्ता प्रकार मूल रूप से `icode` बाइनरी एन्कोडिंग/डिकोडिंग का समर्थन करते हैं और `serde` पर निर्भर नहीं हैं।

## उपयोग का उदाहरण

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // सीधे JumpHash का उपयोग करके 64 बकेट में मैप करें।
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash किसी भी बकेट को हटाने और LIFO पुनर्प्राप्ति का समर्थन करता है।
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing कुंजियों और शार्ड को किसी भी NodeId पर मैप करता है।
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId और ShardId, icode एन्कोडिंग/डिकोडिंग का उपयोग करते हैं, serde पर कोई निर्भरता नहीं।
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## इंटरफ़ेस विवरण

- `hash64`: क्रॉस-प्लेटफ़ॉर्म नियतात्मक 64-बिट सीडेड हैश फ़ंक्शन।
- `jump_hash` और `bucket_in`: स्टेटलेस JumpHash बकेटिंग फ़ंक्शन।
- `MementoHash`: किसी भी स्लॉट को जोड़ने/हटाने का समर्थन करने वाला हैश इंजन, जो मोनोटोनिसिटी और न्यूनतम माइग्रेशन बनाए रखता है।
- `NodeRing`: किसी भी `NodeId` और `ShardId` के लिए डिस्ट्रिब्यूटेड रूटिंग रिंग।
- `NodeId` और `ShardId`: नोड और शार्ड पहचानकर्ता प्रकार जो `icode::Encode` और `icode::Decode` को लागू करते हैं।
- `Error` और `Result`: खाली रिंग, अमान्य बकेट संख्या, डुप्लिकेट नोड और इंडेक्स ओवरफ़्लो जैसी त्रुटि स्थितियों को कवर करते हैं।

## निर्भरताएँ

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
