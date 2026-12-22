# memento_hash

ហាស្របតាមរង្វង់ MementoHash និងរង្វង់នាំផ្លូវថ្នាំង ដែលគាំទ្រការផ្លាស់ទីតូចបំផុត និងការស្តារស្លុតតាមលំដាប់ចុងក្រោយមុនដំបូង។

ពង្រីកពី JumpHash ទៅជាតារាងកត់ត្រាជំនួសដែលមានទំហំតូច។ នៅពេលថ្នាំងណាមួយចូល ឬចេញពីប្រព័ន្ធ មានតែទិន្នន័យនៅក្នុងស្លុតដែលរងឥទ្ធិពលប៉ុណ្ណោះដែលត្រូវផ្លាស់ទី ដោយមិនចាំបាច់ប្រើរង្វង់ថ្នាំងនិម្មិត និងមិនត្រូវការទំហំអង្គចងចាំច្រើនទេ។ ប្រភេទសម្គាល់គាំទ្រការកូដនិងដកកូដប៊ីនារី `icode` ដោយផ្ទាល់ ដោយមិនពឹងផ្អែកលើ `serde`។

## ឧទាហរណ៍ប្រើប្រាស់

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // ប្រើ JumpHash ដោយផ្ទាល់ដើម្បីផ្គូផ្គងទៅនឹងថង់ចំនួន 64។
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash គាំទ្រការដកថង់ណាមួយចេញ និងការស្តារឡើងវិញតាមលំដាប់ចុងក្រោយមុនដំបូង។
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing ផ្គូផ្គងគន្លឹះ និងស៊ីបទៅនឹង NodeId ណាមួយ។
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId និង ShardId ប្រើការកូដនិងដកកូដ icode ដោយមិនពឹងផ្អែកលើ serde។
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## ការពិពណ៌នាអំពីចំណុចប្រទាក់

- `hash64`៖ អាល់ហ្គរីទម់ហាស៍ 64 ប៊ីតដែលផ្តល់លទ្ធផលថេរ និងអាចប្រើបាននៅលើគ្រប់វេទិកា ដោយមានប្រើគន្លងចាប់ផ្តើម។
- `jump_hash` និង `bucket_in`៖ អាល់ហ្គរីទម់បែងចែកថង់ JumpHash ដែលមិនរក្សាស្ថានភាព។
- `MementoHash`៖ ម៉ាស៊ីនហាស៍ដែលគាំទ្រការបន្ថែម ឬលុបស្លុតណាមួយ ដោយនៅតែរក្សាភាពម៉ូណូតូន និងការផ្លាស់ទីតូចបំផុត។
- `NodeRing`៖ រង្វង់នាំផ្លូវបែបចែកចាយសម្រាប់ `NodeId` និង `ShardId` ណាមួយ។
- `NodeId` និង `ShardId`៖ ប្រភេទសម្គាល់ថ្នាំង និងស៊ីបដែលអនុវត្ត `icode::Encode` និង `icode::Decode`។
- `Error` និង `Result`៖ គ្របដណ្តប់លើស្ថានភាពកំហុសដូចជារង្វង់ទទេ ចំនួនថង់មិនត្រឹមត្រូវ ថ្នាំងដដែលៗ និងការលើសនិទស្សន្ត។

## ភាពអាស្រ័យ

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
