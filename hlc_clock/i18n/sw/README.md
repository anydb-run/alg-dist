# hlc_clock

Maktaba ya saa mseto ya monotoniki yenye ukaguzi wa kikomo cha juu cha uendeshaji wa kimwili.

Ndani ya kiini kimoja, hutoa uundaji wa timestampu usiotumia kufunga na wenye monotoniki kali, pamoja na uwezo wa kuunganisha mambo ya kisababishi kati ya nodi. Wakati saa ya mfumo inaposimama au kurudi nyuma, hutegemea kizidishi cha kimantiki kudumisha mpangilio wa pande; na wakati wakati wa kimwili wa mbali unapozidi kizingiti kilichowekwa cha uendeshaji au kizidishi cha kimantiki kinapojaa, hujikataa kusasisha hali ya ndani.

## Mfano wa matumizi

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Unda saa mseto ya kimantiki inayotegemea saa ya kwanza ya uigaji.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Unganisha timestampu za mbali zilizo ndani ya kizingiti cha uendeshaji, huku kizidishi cha kimantiki kikipita za mbali.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Kataa timestampu za mbali zilizozidi kizingiti cha juu cha uendeshaji, huku hali ya ndani ikibaki isiyobadilika.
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

  // Unda saa inayotegemea saa ya mfumo na uendeleze HlcTs ya msingi.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Maelezo ya kiolesura

- `HlcTs`：Timestampu mseto ya kimantiki iliyo na milisecundo za kimwili na kizidishi cha kimantiki, inayounga mkono `tick` na `merge`.
- `WallClock`：Sifa za chanzo cha saa ya kwanza ya milisecundo ya Unix; ina `SysWallClock` ya saa ya mfumo na `MockWallClock` ya majaribio.
- `HlcClock`：Saa mseto ya kimantiki ya kiini kimoja yenye ukaguzi wa uendeshaji `max_drift_ms`, inayotoa `system`, `new`, `now`, `observe`, `last` na `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`：Idadi ya milisecundo ya uendeshaji wa saa za kimwili kati ya nodi inayoruhusiwa kwa chaguo-msingi.
- `HlcErr` na `HlcResult`：Aina za makosa zinazohusu kuzidi kizingiti cha uendeshaji, kujaa kwa kizidishi cha kimantiki, na kizingiti cha uendeshaji kisicho halali.

## Vitegemezi

- [thiserror](https://crates.io/crates/thiserror)
