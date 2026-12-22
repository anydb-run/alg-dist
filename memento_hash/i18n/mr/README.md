# memento_hash

किमान मायग्रेशन आणि लेट-इन-फर्स्ट-आउट स्लॉट पुनर्स्थापना समर्थित करणारा MementoHash कन्सिस्टन्ट हॅशिंग व नोड रूटिंग रिंग.

JumpHash वरून विस्तारित हलक्या रिप्लेसमेंट रेकॉर्ड टेबल; कोणताही नोड ऑनलाइन/ऑफलाइन होताना केवळ प्रभावित स्लॉटमधील डेटाच मायग्रेट होतो, व्हर्च्युअल नोड रिंग किंवा मोठी मेमरी वापराची गरज नाही. आयडेंटिफायर प्रकार मूळतः `icode` बाइनरी एन्कोडिंग/डिकोडिंग समर्थित करतात, `serde` वर अवलंबून नसतात.

## वापराचे उदाहरण

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // थेट JumpHash वापरून 64 बकेट्समध्ये मॅपिंग.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash कोणत्याही बकेटचे निष्कासन आणि लेट-इन-फर्स्ट-आउट पुनर्स्थापना समर्थित करतो.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing कीज आणि शार्ड्सना कोणत्याही NodeId वर मॅप करते.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId आणि ShardId साठी icode एन्कोडिंग/डिकोडिंग वापरली जाते; serde वर कोणतेही अवलंबित्व नाही.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## इंटरफेस स्पष्टीकरण

- `hash64`: प्लॅटफॉर्म-व्यापी निश्चित 64-बिट सीडेड हॅश फंक्शन.
- `jump_hash` आणि `bucket_in`: स्टेटलेस JumpHash बकेटिंग फंक्शन्स.
- `MementoHash`: कोणतेही स्लॉट जोडता/काढता येते, मोनोटोनिसिटी कायम ठेवून किमान मायग्रेशन सुनिश्चित करणारे हॅश इंजिन.
- `NodeRing`: कोणत्याही `NodeId` आणि `ShardId` साठी डिस्ट्रिब्युटेड रूटिंग रिंग.
- `NodeId` आणि `ShardId`: `icode::Encode` आणि `icode::Decode` लागू करणारे नोड आणि शार्ड आयडेंटिफायर प्रकार.
- `Error` आणि `Result`: रिकामी रिंग, अवैध बकेट संख्या, पुनरावृत्त नोड्स आणि इंडेक्स ओव्हरफ्लो यांसारख्या त्रुटी स्थितींचा समावेश.

## अवलंबित्वे

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
