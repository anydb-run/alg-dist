# hlc_clock

Физик тайпылыш өстен чиген тикшерүче монотон кушылма логик сәгать китапханәсе.

Бер ядро эчендә бикәләүсез, катгый монотон таймстамплар булдыру һәм төрле төйеннәр арасында сәбәп-нәтиҗә бәйләнешләрен берләштерү мөмкинлеген тәэмин итә. Система дивар сәгате туктап калганда яки артка борылганда, логик санагычка таянып өлешчә тәртипнең үсүен саклый; ерактагы физик вакыт алдан билгеләнгән тайпылыш чигеннән ашканда яки логик санагыч тулганда җирле халәтне яңартуны кире кага.

## Куллану мисалы

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Симмуляцияләнгән дивар сәгатенә нигезләнгән кушылма логик сәгать булдыру.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Тайпылыш чиге эчендәге ерактагы таймстампларны берләштерү, логик санагычны ерактагысынан югарырак итеп алга этәрү.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Максималь тайпылыш чигеннән ашкан ерактагы таймстампларны кире кагу, җирле халәтне үзгәрешсез калдыру.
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

  // Система дивар сәгатенә нигезләнгән сәгать булдыру һәм аның астындагы HlcTs-ны алга этәрү.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Интерфейс аңлатмасы

- `HlcTs`: физик миллисекундлардан һәм логик санагычтан торган кушылма логик таймстамп; `tick` һәм `merge` функцияләрен хуплый.
- `WallClock`: Unix эра башланган мизгелдән миллисекундларда исәпләнә торган дивар сәгате чыганагының билгесе; эченә система дивар сәгате `SysWallClock` һәм сынау өчен `MockWallClock` керә.
- `HlcClock`: `max_drift_ms` тайпылыш тикшерүе белән бер ядролы кушылма логик сәгать; `system`, `new`, `now`, `observe`, `last` һәм `max_drift_ms` функцияләрен тәкъдим итә.
- `DEFAULT_MAX_DRIFT_MS`: төйеннәр арасында физик сәгатьләрнең рөхсәт ителгән максималь тайпылыш миллисекундлары.
- `HlcErr` һәм `HlcResult`: тайпылыш чигеннән ашу, логик санагычның тулуы һәм тайпылыш чигенең ярамас булуы кебек хата төрләрен колачлый.

## Бәйлелекләр

- [thiserror](https://crates.io/crates/thiserror)
