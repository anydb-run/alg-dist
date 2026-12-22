# hlc_clock

Ֆիզիկական դրիֆտի վերին սահմանի ստուգմամբ մոնոտոն խառը տրամաբանական ժամացույցի գրադարան։

Մեկ միջուկի ներսում ապահովում է առանց կողպեքի, խիստ մոնոտոն ժամանակահարցերի ստեղծում և հանգույցների միջև պատճառական միաձուլման հնարավորություն։ Երբ համակարգի պատի ժամացույցը կանգ է առնում կամ հետ է շրջվում, տրամաբանական հաշվիչը պահպանում է մասնակի կարգի աճը, իսկ երբ հեռավոր կողմի ֆիզիկական ժամանակը գերազանցում է նախապես սահմանված դրիֆտի շեմը կամ տրամաբանական հաշվիչը գերհոսում է, մերժում է տեղային վիճակի թարմացումը։

## Օգտագործման օրինակ

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Ստեղծում ենք սիմուլյացիոն պատի ժամացույցի վրա հիմնված խառը տրամաբանական ժամացույց։
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Միաձուլում ենք դրիֆտի շեմի սահմաններում գտնվող հեռավոր ժամանակահարցերը, իսկ տրամաբանական հաշվիչը առաջ է մղվում՝ գերազանցելով հեռավոր կողմը։
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Մերժում ենք առավելագույն դրիֆտի շեմը գերազանցող հեռավոր ժամանակահարցերը, իսկ տեղային վիճակը մնում է անփոփոխ։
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

  // Ստեղծում ենք համակարգի պատի ժամացույցի վրա հիմնված ժամացույց և առաջ է մղում ենթակա HlcTs-ը։
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Միջերեսի նկարագրություն

- `HlcTs`․ ֆիզիկական միլիվայրկյաններից և տրամաբանական հաշվիչից բաղկացած խառը տրամաբանական ժամանակահարց, որն աջակցում է `tick` և `merge` գործողություններին։
- `WallClock`՝ Unix էպոխայի միլիվայրկյանային պատի ժամացույցի աղբյուրի trait՝ ներկառուցված համակարգային պատի ժամացույցով՝ `SysWallClock`, և թեստային՝ `MockWallClock`։
- `HlcClock`՝ մեկ միջուկային հիբրիդային տրամաբանական ժամացույց՝ `max_drift_ms` շեղման ստուգմամբ, որն ապահովում է `system`, `new`, `now`, `observe`, `last` և `max_drift_ms`։
- `DEFAULT_MAX_DRIFT_MS`՝ հանգույցների միջև ֆիզիկական ժամացույցի լռելյայն թույլատրելի առավելագույն շեղումը՝ միլիվայրկյաններով։
- `HlcErr` և `HlcResult`՝ ընդգրկում են սխալների տեսակներ, ինչպիսիք են շեղման գերազանցումը, տրամաբանական հաշվիչի վարարումը և անվավեր շեղման շեմը։

## Կախվածություններ

- [thiserror](https://crates.io/crates/thiserror)
