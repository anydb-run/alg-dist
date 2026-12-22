# memento_hash

MementoHash nuoseklumo maišavimas ir mazgų maršrutizavimo žiedas, palaikantis minimalų migravimą bei LIFO lizdų atkūrimą.

Remiantis JumpHash sukurtas lengvas pakeitimų registravimo plėtinys: bet kuriam mazgui prisijungus ar atsijungus migruojami tik paveiktų lizdų duomenys, todėl nereikia virtualių mazgų žiedo ir didelės atminties. Identifikatorių tipai natyviai palaiko `icode` dvejetainį kodavimą ir dekodavimą, nepriklausydami nuo `serde`.

## Naudojimo pavyzdys

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // Tiesiogiai naudojamas JumpHash susiejimui su 64 kibirais.
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash palaiko bet kurio kibiro pašalinimą ir LIFO atkūrimą.
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing susieja raktus ir fragmentus su bet kuriuo NodeId.
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId ir ShardId koduojami bei dekoduojami naudojant icode, be serde priklausomybės.
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## Sąsajų aprašymas

- `hash64`: platformoms nepriklausomas deterministinis 64 bitų maišos funkcijos variantas su sėkla.
- `jump_hash` ir `bucket_in`: be būsenos sauganti JumpHash kibiravimo funkcija.
- `MementoHash`: maišos variklis, palaikantis bet kurio lizdo pridėjimą ir pašalinimą, išlaikantis monotoniškumą ir minimalų migravimą.
- `NodeRing`: paskirstytasis maršrutizavimo žiedas, skirtas bet kokiems `NodeId` ir `ShardId`.
- `NodeId` ir `ShardId`: mazgų bei fragmentų identifikatorių tipai, įgyvendinantys `icode::Encode` ir `icode::Decode`.
- `Error` ir `Result`: apima tokias klaidų būsenas kaip tuščias žiedas, netinkamas kibirų skaičius, pasikartojantys mazgai ir indekso perpildymas.

## Priklausomybės

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
