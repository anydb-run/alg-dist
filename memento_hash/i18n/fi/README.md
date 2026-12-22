# memento_hash

MementoHash-konsistenssihashtaus ja solmureititysympyrä, joka tukee minimisiirtoja ja LIFO-kohtapalautusta.

JumpHashiin perustuva kevyt korvaustietuetaulukko: minkä tahansa solmun tullessa verkkoon tai poistuessa siirretään vain siihen liittyvien kohtien data, eikä virtuaalisia solmuympyröitä tai suurta muistinkäyttöä tarvita. Tunnistetyypit tukevat natiivisti `icode`-binäärikoodausta ja -purkua ilman `serde`-riippuvuutta.

## Käyttöesimerkki

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Kartoita suoraan JumpHashilla 64:ään lokeroon.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash tukee minkä tahansa lokeron poistoa ja LIFO-palautusta.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing kartoittaa avaimet ja lohkot mihin tahansa NodeId-tunnisteeseen.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId ja ShardId käyttävät icode-koodausta ja -purkua ilman serde-riippuvuutta.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Rajapintojen kuvaus

- `hash64`: alustariippumaton deterministinen 64-bittinen siemenellinen hajautusfunktio.
- `jump_hash` ja `bucket_in`: tilattomat JumpHash-lokerointifunktiot.
- `MementoHash`: hajautusmoottori, joka tukee minkä tahansa kohdan lisäystä ja poistoa säilyttäen monotonisuuden ja minimisiirrot.
- `NodeRing`: hajautettu reititysympyrä mille tahansa `NodeId`- ja `ShardId`-tunnisteelle.
- `NodeId` ja `ShardId`: solmu- ja lohkotunnistetyypit, jotka toteuttavat `icode::Encode`- ja `icode::Decode`-rajapinnat.
- `Error` ja `Result`: kattavat virhetilat, kuten tyhjä ympyrä, virheellinen lokeromäärä, päällekkäiset solmut ja indeksiylivuoto.

## Riippuvuudet

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
