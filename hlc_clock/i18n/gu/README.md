# hlc_clock

ભૌતિક ડ્રિફ્ટની ઉપરી મર્યાદાની ચકાસણી ધરાવતી એકધારી મિશ્ર તાર્કિક ઘડિયાળ લાઇબ્રેરી।

એક જ કોરમાં લૉક-રહિત અને કડક એકધારી ટાઇમસ્ટેમ્પ જનન તથા ક્રોસ-નોડ કારણાત્મક મર્જનની ક્ષમતા પૂરી પાડે છે। જ્યારે સિસ્ટમની વૉલ ક્લોક સ્થિર થઈ જાય છે અથવા પાછળ જાય છે, ત્યારે તે તાર્કિક કાઉન્ટરના આધારે આંશિક ક્રમમાં વધારો જાળવે છે; અને જ્યારે દૂરના નોડનો ભૌતિક સમય પૂર્વનિર્ધારિત ડ્રિફ્ટ સીમા પાર કરે છે અથવા તાર્કિક કાઉન્ટર ઓવરફ્લો થાય છે, ત્યારે સ્થાનિક સ્ટેટને અપડેટ કરવાનો ઇનકાર કરે છે।

## ઉપયોગનું ઉદાહરણ

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // સિમ્યુલેટેડ વૉલ ક્લોક પર આધારિત મિશ્ર તાર્કિક ઘડિયાળ બનાવો।
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // ડ્રિફ્ટ સીમાની અંદરના દૂરના નોડના ટાઇમસ્ટેમ્પને મર્જ કરો અને તાર્કિક કાઉન્ટરને દૂરના નોડથી આગળ વધારો।
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // મહત્તમ ડ્રિફ્ટ સીમા પાર કરતા દૂરના નોડના ટાઇમસ્ટેમ્પને નકારો અને સ્થાનિક સ્ટેટને અપરિવર્તિત રાખો।
  let too_far = HlcTs::new(2_000, 0);
  if let Err(HlcErr::ClockDriftExceeded {
    remote_ms,
    local_ms,
    max_drift_ms,
  }) = clock.observe(too_far)
  {
    println!(
      "drift rejected: remote={remote_ms}ms local={local_ms}ms limit={max_drift_ms}ms last={:?}",
      clock.last()
    );
  }

  // સિસ્ટમની વૉલ ક્લોક પર આધારિત ઘડિયાળ બનાવો અને તેના હેઠળના HlcTsને આગળ વધારો।
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## ઇન્ટરફેસ વિવરણી

- `HlcTs`: ભૌતિક મિલિસેકન્ડ અને તાર્કિક કાઉન્ટરથી બનેલું મિશ્ર તાર્કિક ટાઇમસ્ટેમ્પ, જે `tick` અને `merge`ને સપોર્ટ કરે છે।
- `WallClock`: Unix યુગના મિલિસેકન્ડ પર આધારિત વૉલ ક્લોક સ્રોતની વિશેષતા; તેમાં અંતર્નિહિત સિસ્ટમ વૉલ ક્લોક `SysWallClock` અને પરીક્ષણ માટેની `MockWallClock` સામેલ છે।
- `HlcClock`: `max_drift_ms` ડ્રિફ્ટ ચકાસણી ધરાવતી એક-કોર મિશ્ર તાર્કિક ઘડિયાળ, જે `system`, `new`, `now`, `observe`, `last` અને `max_drift_ms` પૂરી પાડે છે।
- `DEFAULT_MAX_DRIFT_MS`: નોડો વચ્ચેની ભૌતિક ઘડિયાળોના ડ્રિફ્ટ માટે ડિફૉલ્ટ રીતે અનુમત મહત્તમ મિલિસેકન્ડ।
- `HlcErr` અને `HlcResult`: ડ્રિફ્ટ સીમા પાર થવી, તાર્કિક કાઉન્ટર ઓવરફ્લો થવું અને અવૈધ ડ્રિફ્ટ સીમા જેવી ત્રુટિ-પ્રકારોને આવરી લે છે।

## નિર્ભરતાઓ

- [thiserror](https://crates.io/crates/thiserror)
