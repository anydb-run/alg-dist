# hlc_clock

Физикалык дрейфтин жогорку чегин текшерүүчү монотондук аралаш логикалык саат китепканасы.

Бир өзөктүн ичинде кулпусуз, так монотондук таймстамптарды түзүү жана түйүндөр аралыгындагы себептик бириктирүү мүмкүнчүлүгүн камсыздайт. Системанын дубал сааты токтоп калганда же артка кайтарылганда логикалык санагычтын жардамы менен иреттүү өсүштү сактайт; алыскы түйүндүн физикалык убактысы алдын ала белгиленген дрейф чегинен ашканда же логикалык санагыч толуп калганда жергиликтүү абалды жаңыртуудан баш тартат.

## Колдонуу мисалы

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Симулдалган дубал саатына негизделген аралаш логикалык саатты түзүү.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Дрейф чегинин ичиндеги алыскы таймстамптарды бириктирүү; логикалык санагыч алыскыдан ашып иштелет.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Максималдуу дрейф чегинен ашкан алыскы таймстамптарды четке кагуу; жергиликтүү абал өзгөрбөй калат.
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

  // Системанын дубал саатына негизделген саатты түзүп, негизги HlcTs'ти иштетүү.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Интерфейске түшүндүрмө

- `HlcTs`: физикалык миллисекундадан жана логикалык санагычтан турган аралаш логикалык таймстамп; `tick` жана `merge` ыкмаларын колдойт.
- `WallClock`: Unix эрасынан бери өткөн миллисекундаларды камсыздаган дубал саатынын мүнөздөмөсү; курамына системалык дубал сааты `SysWallClock` жана тесттик `MockWallClock` кирет.
- `HlcClock`: `max_drift_ms` дрейф текшерүүсү бар бир өзөктүк аралаш логикалык саат; `system`, `new`, `now`, `observe`, `last` жана `max_drift_ms` ыкмаларын камсыздайт.
- `DEFAULT_MAX_DRIFT_MS`: түйүндөр ортосундагы физикалык сааттардын дрейфине уруксат берилүүчү дефолт максималдуу миллисекунда саны.
- `HlcErr` жана `HlcResult`: дрейф чегинен ашуу, логикалык санагычтын толуп калышы жана дрейф чегинин мыйзамсыз мааниси сыяктуу ката түрлөрүн камтыйт.

## Көз карандылыктар

- [thiserror](https://crates.io/crates/thiserror)
