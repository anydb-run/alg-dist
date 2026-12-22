# memento_hash

MementoHash konsekventās haša un mezglu maršrutēšanas aplis, kas atbalsta minimālu migrāciju un pēdējais ienāca, pirmais iznāca (LIFO) slotu atjaunošanu.

Pamatojoties uz JumpHash paplašināta ar vieglu aizstāšanas ierakstu tabulu: jebkuram mezglam pievienojoties vai noņemoties, migrē tikai attiecīgo slotu dati, nav vajadzīgi virtuālo mezglu apļi liels atmiņas patēriņš. Identifikatoru tipi natīvi atbalsta `icode` bināro kodēšanu un dekodēšanu, bez atkarības no `serde`.

## Lietošanas piemērs

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Tieši izmantot JumpHash, lai kartētu uz 64 spaiņiem.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash atbalsta jebkura spaiņa noņemšanu un LIFO atjaunošanu.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing kartē atslēgas un šķelienus uz jebkuru NodeId.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId un ShardId tiek kodēti un dekodēti ar icode, bez serde atkarības.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Saskarnes apraksts

- `hash64`: platformām neatkarīga deterministiska 64 bitu hasha funkcija ar sēklu.
- `jump_hash` un `bucket_in`: bezstāvokļa JumpHash funkcijas spaiņu sadalei.
- `MementoHash`: haša dzinējs, kas atbalsta jebkura slota pievienošanu un noņemšanu, saglabājot monotonicitāti un minimālu migrāciju.
- `NodeRing`: izplatīts maršrutēšanas aplis, kas paredzēts jebkādiem `NodeId` un `ShardId`.
- `NodeId` un `ShardId`: mezglu un šķelienu identifikatoru tipi, kas implementē `icode::Encode` un `icode::Decode`.
- `Error` un `Result`: aptver tādus kļūdu stāvokļus kā tukšs aplis, nederīgs spaiņu skaits, dubultoti mezgli un indeksa pārplūšana.

## Atkarības

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
