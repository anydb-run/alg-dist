# memento_hash

MementoHash კონსისტენტური ჰეშირება და კვანძების მარშრუტიზაციის რგოლი, რომელიც მხარს უჭერს მინიმალურ მიგრაციასა და LIFO სლოტების აღდგენას.

JumpHash-ზე დაფუძნებული მსუბუქი ჩანაცვლების ჩანაწერების ცხრილის გაფართოება: ნებისმიერი კვანძის ონლაინ/ოფლაინ მდგომარეობაში გადასვლისას მხოლოდ დაზარალებული სლოტების მონაცემები მიგრირდება, ვირტუალური კვანძების რგოლისა და დიდი მეხსიერის გამოყენების გარეშე. იდენტიფიკატორის ტიპი ნატურალურად მხარს უჭერს `icode` ბინარულ კოდირებასა და დეკოდირებას და არ არის დამოკიდებული `serde`-ზე.

## გამოყენების მაგალითი

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // პირდაპირ გამოიყენეთ JumpHash 64 კონაზე მასშტაბირებისთვის.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash მხარს უჭერს ნებისმიერი კონის მოცილებასა და LIFO აღდგენას.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing გადმოაქცევს გასაღებსა და შარდს ნებისმიერ NodeId-ზე.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId და ShardId იყენებს icode-ის კოდირებასა და დეკოდირებას, serde-ზე დამოკიდებულების გარეშე.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## ინტერფეისის აღწერა

- `hash64`: პლატფორმებს შორის დეტერმინისტული 64-ბიტიანი ჰეშირების ფუნქცია სათესლე მნიშვნელობით.
- `jump_hash` და `bucket_in`: მდგომარეობის გარეშე JumpHash კონებად დაყოფის ფუნქციები.
- `MementoHash`: ჰეშირების ძრავა, რომელიც მხარს უჭერს ნებისმიერი სლოტის დამატებასა და წაშლას, მონოტონურობისა და მინიმალური მიგრაციის შენარჩუნებით.
- `NodeRing`: განაწილებული მარშრუტიზაციის რგოლი ნებისმიერი `NodeId`-სა და `ShardId`-სთვის.
- `NodeId` და `ShardId`: კვანძისა და შარდის იდენტიფიკატორის ტიპები, რომლებიც ახორციელებენ `icode::Encode`-სა და `icode::Decode`-ს.
- `Error` და `Result`: მოიცავს ისეთ შეცდომის მდგომარეობებს, როგორებიცაა ცარიელი რგოლი, არაკორექტული კონების რაოდენობა, გამეორებული კვანძები და ინდექსის ზღვრის გადაჭარბება.

## დამოკიდებულებები

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
