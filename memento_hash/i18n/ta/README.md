# memento_hash

குறைந்தபட்ச இடமாற்றத்தையும் பின்னர் வந்தவை முதலில் மீட்டமைக்கப்படும் ஸ்லாட் மீட்பையும் ஆதரிக்கும் MementoHash ஒத்திசைவு ஹாஷிங் மற்றும் நோடு வழிசெலுத்தல் வளையம்.

JumpHash-ஐ விரிவாக்கி லேசான மாற்றுப் பதிவுப் பட்டியல் உருவாக்கப்பட்டுள்ளது; எந்த நோடும் இணைக்கப்படும்போதோ அல்லது இணைப்பு நீக்கப்படும்போதோ, பாதிக்கப்பட்ட ஸ்லாட்டுகளின் தரவு மட்டுமே இடமாற்றப்படும். இதற்கு மெய்நிகர் நோடு வளையமோ அதிக நினைவகப் பயன்பாடோ தேவையில்லை. அடையாள வகைகள் இயல்பாகவே `icode` இரும குறியாக்கம்/குறிவிலக்கத்தை ஆதரிக்கின்றன; `serde`-ஐச் சார்ந்திருக்காது.

## பயன்பாட்டு எடுத்துக்காட்டு

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // JumpHash-ஐப் பயன்படுத்தி நேரடியாக 64 குட்டைகளுக்கு வரைபடமாக்கவும்.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash எந்தக் குட்டையையும் நீக்குவதையும், பின்னர் வந்தவை முதலில் மீட்டமைக்கும் முறையில் மீட்பதையும் ஆதரிக்கிறது.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing விசைகளையும் பிரிவுகளையும் எந்த NodeId-க்கும் வரைபடமாக்குகிறது.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId மற்றும் ShardId ஆகியவை icode மூலம் குறியாக்கம்/குறிவிலக்கம் செய்யப்படுகின்றன; serde சார்பு இல்லை.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## இடைமுக விளக்கம்

- `hash64`: தளங்களுக்கு இடையே தீர்மானிக்கக்கூடிய, விதை அளிக்கப்பட்ட 64-பிட் ஹாஷ் சார்பு.
- `jump_hash` மற்றும் `bucket_in`: நிலையற்ற JumpHash குட்டைப்பிரிப்பு சார்புகள்.
- `MementoHash`: எந்த ஸ்லாட்டையும் சேர்த்தல்/நீக்கல் ஆதரித்து, ஒற்றைநிலைத்தன்மையையும் குறைந்தபட்ச இடமாற்றத்தையும் பேணும் ஹாஷ் இயந்திரம்.
- `NodeRing`: எந்த `NodeId` மற்றும் `ShardId`-க்கும் ஏற்ற விநியோக வழிசெலுத்தல் வளையம்.
- `NodeId` மற்றும் `ShardId`: `icode::Encode` மற்றும் `icode::Decode`-ஐ செயல்படுத்தும் நோடு மற்றும் பிரிவு அடையாள வகைகள்.
- `Error` மற்றும் `Result`: வெற்று வளையம், செல்லாத குட்டை எண்ணிக்கை, நகலான நோடுகள், குறியீட்டு வழிதல் போன்ற பிழை நிலைகளை உள்ளடக்குகிறது.

## சார்புகள்

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
