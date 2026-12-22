# hlc_clock

Физикалық дрейфтің жоғарғы шегін тексеретін монотонды аралас логикалық сағат кітапханасы.

Бір ядро ішінде құлпысыз, қатаң монотонды уақыт белгілерін генерациялау және түйіндер арасындағы себептік деректерді біріктіру мүмкіндігін ұсынады. Жүйенің қабырға сағаты тоқтап қалса немесе кері қайтарылса, логикалық санағыштың көмегімен ішінара реттелген өсу қалпын сақтайды; ал қашықтағы физикалық уақыт алдын ала белгіленген дрейф шегінен асып кетсе немесе логикалық санағыш тасып кетсе, жергілікті күйді жаңартудан бас тартады.

## Қолдану мысалы

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Аналогты қабырға сағатына негізделген аралас логикалық сағат жасау.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Дрейф шегінің ішіндегі қашықтағы уақыт белгілерін біріктіру және логикалық санағышты қашықтағыдан асып кететіндей ілгерілету.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Ең жоғарғы дрейф шегінен асатын қашықтағы уақыт белгілерінен бас тарту және жергілікті күйді өзгеріссіз сақтау.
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

  // Жүйенің қабырға сағатына негізделген сағат жасау және негізгі HlcTs-ті ілгерілету.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Интерфейстерге түсіндірме

- `HlcTs`: физикалық миллисекунд пен логикалық санағыштан құралған аралас логикалық уақыт белгісі; `tick` пен `merge` операцияларын қолдайды.
- `WallClock`: Unix эрасынан бастап есептелген миллисекундтық қабырға сағатының дереккөзі; жүйенің қабырға сағаты `SysWallClock` пен тестілеуге арналған `MockWallClock` кітапханаға кіреді.
- `HlcClock`: `max_drift_ms` дрейфін тексеретін бір ядролы аралас логикалық сағат; `system`, `new`, `now`, `observe`, `last` және `max_drift_ms` әдістерін ұсынады.
- `DEFAULT_MAX_DRIFT_MS`: түйіндер арасындағы физикалық сағаттардың дрейфі бойынша рұқсат етілетін ең жоғарғы миллисекундық мәнің әдепкі қаді.
- `HlcErr` және `HlcResult`: дрейф шегінен асу, логикалық санағыштың тасып кетуі және заңсыз дрейф шегі сияқты қателік түрлерін қамтиды.

## Тәуелділіктер

- [thiserror](https://crates.io/crates/thiserror)
