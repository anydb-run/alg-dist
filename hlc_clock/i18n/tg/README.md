# hlc_clock

Китобхонаи соати мантиқии омехтаи монотонӣ бо санҷиши ҳадди болоии дрейфи физикӣ.

Дар дохили як ядро тавлиди беқулфи қатъиян монотонии тамғаҳои замон ва муттаҳидсозии сабабии байнигиреҳиро фароҳам меорад. Ҳангоми қарор ё ақибравии соати умумии система бо такя ба шуморандаи мантиқӣ афзоиши тартиби қисмиро нигоҳ медорад ва вақте ки вақти физикии дур аз ҳадди пешакӣ муқарраршудаи дрейф гузарад ё шуморандаи мантиқӣ аз ҳад зиёд шавад, навсозии ҳолати маҳаллиро рад мекунад.

## Мисоли истифода

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Соати мантиқии омехтаро бо такя ба соати умумии тақлидшуда эҷод кунед.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Тамғаҳои замони дурро дар дохили ҳадди дрейф муттаҳид кунед ва шуморандаи мантиқиро аз дур пеш баред.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Тамғаҳои замони дуреро, ки аз ҳадди максималии дрейф гузаштаанд, рад кунед ва ҳолати маҳаллиро тағйир надиҳед.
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

  // Соатеро бо такя ба соати умумии система эҷод кунед ва HlcTs-и поёнӣро пеш баред.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Шарҳи интерфейсҳо

- `HlcTs`: Тамғаи замонии мантиқии омехта, ки аз миллисонияҳои физикӣ ва шуморандаи мантиқӣ иборат буда, `tick` ва `merge`-ро дастгирӣ мекунад.
- `WallClock`: Хусусияти манбаи соати умумии миллисониявии даврони Unix; дар дохил соати умумии система `SysWallClock` ва барои санҷиш `MockWallClock` мавҷуданд.
- `HlcClock`: Соати мантиқии омехтаи якядрӣ бо санҷиши дрейфи `max_drift_ms`, ки `system`, `new`, `now`, `observe`, `last` ва `max_drift_ms`-ро фароҳам меорад.
- `DEFAULT_MAX_DRIFT_MS`: Шумораи пешфарзи миллисонияҳои ҳадди иҷозашудаи дрейфи соатҳои физикӣ байни гиреҳҳо.
- `HlcErr` ва `HlcResult`: Намудҳои хато, аз ҷумла гузаштан аз ҳадди дрейф, аз ҳад зиёд шудани шуморандаи мантиқӣ ва ҳадди дрейфи ғайриқонуниро фаро мегиранд.

## Вобастагиҳо

- [thiserror](https://crates.io/crates/thiserror)
