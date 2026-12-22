# memento_hash

MementoHash કન્સિસ્ટન્સી હેશિંગ તથા નોડ રૂટિંગ રિંગ, જે ન્યૂનતમ માઇગ્રેશન અને લેટ-ઇન-ફર્સ્ટ-આઉટ સ્લોટ રિકવરીને સપોર્ટ કરે છે।

JumpHash પર આધારિત હળવું રિપ્લેસમેન્ટ રેકોર્ડ ટેબલ; કોઈપણ નોડ ઑનલાઇન/ઓફલાઇન થવા સમયે માત્ર અસરગ્રસ્ત સ્લોટના ડેટાનું માઇગ્રેશન થાય છે, જેથી વર્ચ્યુઅલ નોડ રિંગ અને વધારે મેમરી વપરાશની જરૂર નથી। ઓળખ પ્રકાર સ્થાનિક રીતે `icode` બાઇનરી એન્કોડિંગ/ડિકોડિંગને સપોર્ટ કરે છે અને `serde` પર નિર્ભર નથી।

## ઉપયોગનું ઉદાહરણ

```rust
use core::error::Error as StdError;

use memento_hash::{MementoHash, NodeId, NodeRing, ShardId, bucket_in};

fn main() -> Result<(), Box<dyn StdError>> {
  // સીધા જ JumpHash દ્વારા 64 બકેટમાં મેપિંગ કરો।
  let b = bucket_in(b"tenant:1:table:2", 64)?;
  println!("jump bucket: {b}");

  // MementoHash કોઈપણ બકેટ દૂર કરવા અને લેટ-ઇન-ફર્સ્ટ-આઉટ રીતે પુનઃસ્થાપિત કરવાનું સપોર્ટ કરે છે।
  let mut engine = MementoHash::new(4)?;
  engine.remove_bucket(1)?;
  let mapped = engine.bucket(b"orders/42");
  let restored = engine.add_bucket()?;
  println!("mapped: {mapped}, restored: {restored}");

  // NodeRing કી અને શાર્ડને કોઈપણ NodeIdમાં મેપ કરે છે।
  let mut ring = NodeRing::new(&[NodeId(10), NodeId(20), NodeId(30)])?;
  let owner = ring.route_shard(ShardId(7));
  ring.remove_node(NodeId(20))?;
  let after = ring.route_shard(ShardId(7));
  println!("owner before: {owner}, after: {after}");

  // NodeId અને ShardId માટે icode એન્કોડિંગ/ડિકોડિંગનો ઉપયોગ થાય છે; serde પર કોઈ નિર્ભરતા નથી।
  let raw = icode::encode(&owner);
  let decoded: NodeId = icode::decode(&raw)?;
  println!("icode roundtrip: {decoded}");
  Ok(())
}
```

## ઇન્ટરફેસ વિવરણી

- `hash64`: પ્લેટફોર્મ-વ્યાપી નિશ્ચિત 64-બિટ સીડયુક્ત હેશ ફંક્શન।
- `jump_hash` અને `bucket_in`: સ્ટેટલેસ JumpHash બકેટિંગ ફંક્શન।
- `MementoHash`: કોઈપણ સ્લોટ ઉમેરવા/હટાવવાનું સપોર્ટ કરતું, એકદિશતા અને ન્યૂનતમ માઇગ્રેશન જાળવતું હેશ ઇન્જિન।
- `NodeRing`: કોઈપણ `NodeId` અને `ShardId` માટેનું વિતરિત રૂટિંગ રિંગ।
- `NodeId` અને `ShardId`: `icode::Encode` તથા `icode::Decode` અમલમાં મૂકતા નોડ અને શાર્ડ ઓળખ પ્રકાર।
- `Error` અને `Result`: ખાલી રિંગ, અમાન્ય બકેટ સંખ્યા, પુનરાવર્તિત નોડ અને ઇન્ડેક્સ ઓવરફ્લો જેવી ત્રુટિ સ્થિતિઓને આવરી લે છે।

## નિર્ભરતાઓ

- [ihash](https://crates.io/crates/ihash)
- [icode](https://crates.io/crates/icode)
- [thiserror](https://crates.io/crates/thiserror)
