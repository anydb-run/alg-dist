# memento_hash

ন্যূনতম মাইগ্রেশন এবং লাস্ট-ইন-ফার্স্ট-আউট স্লট পুনরুদ্ধার সমর্থনকারী MementoHash কনসিস্টেন্ট হ্যাশিং ও নোড রাউটিং রিং।

JumpHash-এর ওপর ভিত্তি করে একটি হালকা রিপ্লেসমেন্ট রেকর্ড টেবিল তৈরি করা হয়েছে; যেকোনো নোড অনলাইন বা অফলাইন হলে কেবল প্রভাবিত স্লটের ডেটা মাইগ্রেট হয়, ভার্চুয়াল নোড রিং বা বিপুল মেমোরি ব্যবহারের প্রয়োজন হয় না। আইডেন্টিফায়ার টাইপটি নেটিভভাবে `icode` বাইনারি এনকোডিং-ডিকোডিং সমর্থন করে এবং `serde`-এর ওপর নির্ভরশীল নয়।

## ব্যবহারের উদাহরণ

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // সরাসরি JumpHash ব্যবহার করে 64টি বাকেটে ম্যাপ করুন।
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash যেকোনো বাকেট অপসারণ এবং লাস্ট-ইন-ফার্স্ট-আউট পুনরুদ্ধার সমর্থন করে।
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing কী এবং শার্ডকে যেকোনো NodeId-এ ম্যাপ করে।
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId এবং ShardId-এর জন্য icode এনকোডিং-ডিকোডিং ব্যবহৃত হয়, serde-এর কোনো নির্ভরতা নেই।
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## ইন্টারফেস বিবরণ

- `hash64`: ক্রস-প্ল্যাটফর্ম নির্ধারিত 64-বিট সিডযুক্ত হ্যাশ ফাংশন।
- `jump_hash` এবং `bucket_in`: স্টেটবিহীন JumpHash বাকেটিং ফাংশন।
- `MementoHash`: যেকোনো স্লট যোগ বা অপসারণ সমর্থনকারী এবং মনোটোনিসিটি ও ন্যূনতম মাইগ্রেশন বজায় রাখা হ্যাশ ইঞ্জিন।
- `NodeRing`: যেকোনো `NodeId` ও `ShardId`-ভিত্তিক বিতরণকৃত রাউটিং রিং।
- `NodeId` এবং `ShardId`: `icode::Encode` ও `icode::Decode` বাস্তবায়নকারী নোড ও শার্ড আইডেন্টিফায়ার টাইপ।
- `Error` এবং `Result`: শূন্য রিং, অবৈধ বাকেট সংখ্যা, পুনরাবৃত্ত নোড এবং ইনডেক্স ওভারফ্লোর মতো ত্রুটি পরিস্থিতি কভার করে।

## নির্ভরতা

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
