# auto_conc

ለብዙ ግንኙነቶች እና ብዙ ቶኬኖች ተዛመድቶ የሚጠሩ፣ ተስማሚ የተዛመደ አደረግ አስተዳዳሪ፣ በ [hio](https://docs.rs/hio) አንድ ኮር አሲንክሮነስ ግብረ-መሳሪያ ላይ የሚሰራ።

የላይኛ-አፍቃሪ አገልግሎት እውነተኛ የፍጥነት-ገደብ ወሰን ብዙውን ጊዜ በጊዜ እና በቁልፍ ክፍያ ምርጫ ይቀያየራል፤ ቋሚ ተዋህዶ ቁጥር ወይም አቅምን ያበላስ ወይም በተደጋጋሚ ፍጥነት ገደብ ያነሳሳል።

`auto_conc` ለእያንዳንዱ ስሎት ከ `1` ጀምሮ ተዋህዶ ወሰን በፍጹም ይፈትሻል፣ በመጀመሪያ-ቅጽል ቅጥያት አቅጣጫ እና በመልስ ውጤቶች በሰላማ መስኮት ያስተካክላል፣ እና ፍጥነት ገደብ ወይም ቋሚ መጥፋት ሲከሰት ስሎቶችን ያቀያይራል እና ያለጣል።

## አጠቃቀም

Linux በነባሪ `hio/uring`ን ያስችላል። አፕሊኬሽኑ `hio/epoll`ንም በአንድ ጊዜ ከሚያስችል በኋላ፣ ከርነል ወይም ኮንቴይነር `io_uring`ን ከዘጋ፣ በሥራ ጊዜ በራሱ ወደ `epoll` ይመለሳል። `epoll` ብቻ ሲጠቀም፣ አፕሊኬሽኑ የዚህን ላይብረሪ እና የ`hio`ን ነባሪ ባህሪያት ማጥፋት እንዲሁም `hio/epoll`ን ማስችል አለበት።

```rust
//! ተለዋዋጭ ስሎት-አንድ ማስተላለፊ ናሙና፡ ሌሲ ማግኘት፣ የመጀመሪያ-ቅጽል ጊዜ ሪፖርት፣ ፍጥነት ገደብ ቅዝቃዜ ሙከራ እና ስናፕሾት ማንብብ
//!
//! cargo run -p auto_conc --example sim

use std::{num::NonZeroU16, time::Duration};

use auto_conc::{Acquire, Cfg, Hub, Outcome, Prio, SlotSet};

#[hio::main]
async fn main() {
  let hub = Hub::with_cfg(
    2,
    Cfg {
      max_conc: NonZeroU16::new(64).unwrap(),
      ..Cfg::default()
    },
  );
  let mut avoid = SlotSet::new(2);

  // በ `New` ቅድሚያ የመጀመሪያውን አገዳጅ ስሎት ይጠይቅ
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
    let slot = lease.slot();
    // የመጀመሪያውን ባይት ጊዜን ምላጅ መረጃ ሲደርስ ወቅታዊ ማግባት
    lease.on_first_byte(Duration::from_millis(120));
    // ስሎቱ 429 ፍጥነት ገደብ እንዲያነሳሳ ያሳይ፣ የቅዝቃዜ ምክረ-ጊዜ ይቀላቀል
    let wait = lease.settle(Outcome::Congest {
      severity: 1.0,
      retry_after: Some(Duration::from_millis(50)),
      tok: 0,
    });
    avoid.set(slot);
    println!("slot {slot} backed off, cool={wait:?}");
  }

  // በግፊት ጊዜ ላይ በቅዝቃዜ ያለቁ ስሎቶችን ስብረ፣ ወደ ሌላ ጤናማ ስሎት በራስ-ሰር ማስተላለፊ
  if let Acquire::Lease(mut lease) = hub.acquire(Prio::Retry, &avoid).await {
    let slot = lease.slot();
    lease.on_first_byte(Duration::from_millis(90));
    lease.settle(Outcome::Ok { tok: 420 });
    println!("retry succeeded on slot {slot}");
  }

  let snap = hub.snap();
  println!("peak={} cap={} tok={}", snap.peak, snap.cap, snap.tok);
}
```

ናሙና አሂብ፡

```bash
cargo run -p auto_conc --example sim
```

## በይነገጽ

### Hub

ብዙ-ስሎት ተለዋዋጭ ተዋህዶ ማስተላለፊ ዛሬዕንገድ።

- `Hub::new(slot_cnt, max_conc)`፡ በነፃ ቅንጥብ፣ የተወሰነ ስሎት ቁጥር እና በጠቀሜታ የተዋህዶ ጠቅላላ ወሰን ማስተላለፊ ይፍጠር
- `Hub::with_cfg(slot_cnt, cfg)`፡ በተጣመረ `Cfg` ማስተላለፊ ይፍጠር
- `acquire(prio, avoid)`፡ በቅድሚያ የአገዳጅ ስሎት ሌሲ ይጠይቅ፣ በ `avoid` ውስጥ ያሉ ስሎቶችን ይስቀት፣ `Acquire` ይመልሳል
- `snap()`፡ በጠቀሜታ አጠቃላይ ስናፕሾት `HubSnap` ይመልሳል (አሁን ተዋህዶ፣ ያገቡ ጥላማዎች ቁጥር፣ አሁን መስኮት እና `cap`፣ ታሪካዊ ከፍተኛ፣ በሰንሰለት ያሉ ቁጥር፣ ህያው ስሎቶች ቁጥር፣ ተቀባይ ቶከን ቁጥር)
- `slot_snap(slot)`፡ የተወሰነ ስሎት `SlotSnap` ስናፕሾት ይመልሳል

### Cfg እና DEFAULT_MAX

ማስተላለፊ ቅንጥብ፡

- `DEFAULT_MAX`፡ በነፃ በጠቀሜታ ተዋህዶ ወሰን `4096` (አንድ ስሎት ግን ከ `1` ጀምሮ ይፈትሳል)
- `max_conc`፡ በጠቀሜታ ተዋህዶ ጠቅላላ ወሰን
- `probe_step`፡ መረጃ ተረጋግጦ ትርጉም ሲሆን ዝቅተኛው የመስጫ ማስፋት ጊዜ (ቋሚ `1s`፣ ወደ `0` ሲቀየር በመጀመሪያ ባይት የመድረሻ ፍጥነት ብቻ መስጫ ማስፋት)
- `base_cool` / `max_cool`፡ ፍጥነት ገደብ ቅዝቃዜ መሰረታዊ እና ከፍተኛ ጊዜ (በነፃ `1s` ከ `30s`)
- `pace_gap`፡ ማዕረግ ስሎት ተዛማጅ ማስተግበር አነስተኛ ርቀት (በነፃ `25ms`)

### Acquire እና Lease

- `Acquire::Lease(lease)`፡ የተገኘ የሽግግር ሥጋጣጣ፤ `slot()` የሽግግር ገንብ ይመልሳል፣ `on_first_byte(ttft)` የመጀመሪያውን የምላጅ መረጃ ሲደርስ የጥንካዳ ዳራ ይቀያይራል እና የፈጣን ጀምር መስጫ ማስፋት ይገብሳል፣ `settle(outcome)` ይህን ጥያቄ ይጨርሳል እና የማቋረጥ ማሳያ ይመልሳል
- `Acquire::Exhausted`፡ ህያው ስሎቶች አሉ፣ ነገር ግን ሁሉም በ `avoid` ተሸፍነዋል
- `Acquire::AllDead`፡ ሁሉም ስሎቶች ቋሚ ጠፍተዋል (ወይም ስሎት ቁጥር `0` ነው)

`Lease` ከ `settle` በፊት ከተደረገ በ `Outcome::Abort` ንቁ በራስ-ሰር ክፍያ ይመልሳል።

### Outcome

ጥላማ ማስቀመጫ ማጣቀሻ፡

- `Outcome::Ok { tok }`፡ ጥላማ አስኬት ሆኖ ቶከን ቁጥር ተቀባይ
- `Outcome::Congest { severity, retry_after, tok }`፡ ፍጥነት ገደብ፣ ክብነት ጭነት ወይም ስርዓት ድንዝ፣ መስኮት ማጣሪያ እና ቅዝቃዜ ያነሳሳል
- `Outcome::Abort`፡ ንቁ-ጠቀስ ወይም ያልተጋፈተ ጭነት መጥፋት፣ ስሎት ብቻ ይመልሳል መስኮት አይቀንስም
- `Outcome::Dead { code }`፡ ምርጫ ወይም ክፍያ ቁጥር ቋሚ ጠፍቷል (ለምሳሌ HTTP 401–403)፣ ስሎቱን ቋሚ ይለጥ

### Prio、Phase እና SlotSet

- `Prio`፡ ጥላማ ሰንሰለት ሶስት-ደረጃ ቅድሚያ፣ በቅደም ተከታይ `Retry` (እንደገና ሙከራ)፣ `Cont` (ቀጣይ ፍሰት ብዙ ዙሪያ) እና `New` (አዲስ ስራ)
- `Phase`፡ የስልት ግጭት ደረጃ፣ የሚያካትቱ `Idle`፣ `Fast` (ፈጣን ጀማር)፣ `Probe`፣ `Cruise`፣ `Cool`፣ `Recover` እና `Dead`
- `SlotSet`፡ ልኬት ያላለበትን ያሳደደ ስሎቶችን የሚያሳይ ደንብ ቤት-ምንጭ፣ `<= 64` ስሎቶች ሁሉ ውስጣዊ ያልሆነ ምድር ለውጥ

## ሜካኒዝም

- በመረጃ የተመራ የፈጣን ጀምር፡ ለእያንዳንዱ ሽግግር ከ `Idle` የመጀመሪያውን ጥያቄ ሲልጥፍ ወደ `Fast` ደረጃ ይገባል፣ ከ `1` ላይ ተጀምሮ በአንድ ጊዜ ከ `1` በልዩ ያልተቀበለ ወይም የማያስገብ የኒ-ፊሊት ጥያቄ ይጸናል፤ የመጀመሪያውን የምላጅ መረጃ ሲደርስ እና ከቀድሞው መስጫ ማስፋት ጊዜ ከ `probe_step` (ቋሚ `1` ሰከንድ፣ ወደ `0` ማድረስ ይቻላል) በልዩ ከሆነ ብቻ `1` ይጨምራል እና ቀጣዩ ምስጋገር ይፈቅድ፣ እስከ መጀመሪያው ጭማቂ ወይም ስህተት ድረስ
- በፍሰት የተያዘ መግለቂያ፡ በ `Fast` ደረጃ ማንኛውም ዝምኝ ስህተት ወይም ከዚያ በኋላ ጭማቂ ሲከሰት የፈጣን ጀምር ምታጥፍ እና መግለቂያ ይገባል፤ በተመሳሳይ ዘርፈ-ሣፋ ምስጋገር ስህተት አንድ ጊዜ ብቻ መስጫ ይቀንሳል፣ ዝቅተኛ ደረጃ ወደ መጀመሪያውን የምላጅ መረጃ የተቀበሉ በፍሰት ውስጥ ያሉ ጥያቄዎች ቁጥር ይያዛል፣ የተከብባ ወጥ-ጨው መስጫ መቀነስ ለማስተላለፍ
- ባለአንድ ፍትና መገናኘት፡ ከማቋረጥ በኋላ ወደ `Recover` ደረጃ ይገባል፣ ከ `1` በልዩ ያልተረጋገጠ ጥያቄ ለመገናኘት ይፈቅዳል፣ የመጀመሪያውን የምላጅ መረጃ ሲደርስ ወደ `Cruise` ይለቃል እና ሁሉንም መስጫ ይከፈታል
- ሶስት-ደረጃ O(1) ሰንሰለት እና አንድ ቶይመር፡ ስሎት ሰላብ እና አንድ ቶይመር ዘንድ ይጠቀማል፣ ስራ ተጠፋ ሲሆን ወይም ጊዜ አልፎ ፊውችር ሲተኛ O(1) ግጥም፣ በታላ ንፍፈት የለም
