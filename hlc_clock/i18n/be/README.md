# hlc_clock

Бібліятэка манатоннай змешанай лагічнай гадзіннікавай сістэмы з праверкай верхняй мяжы фізічнага зруху.

Забяспечвае на адным ядры безбар’ернае стварэнне строга манатонных часавых метак і зліццё прычынна-звязаных падзей паміж вузламі. Калі сістэмныя насавыя гадзіннікі спыняюцца або перамотваюцца назад, лагічны лічыльнік падтрымлівае ўзрастанне частковага парадку; абнаўленне лакальнага стану адхіляецца, калі фізічны час на аддаленым вузле перавышае зададзены парог зруху або лагічны лічыльнік перапаўняецца.

## Прыклад выкарыстання

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Стварэнне змешанай лагічнай гадзіннікавай сістэмы на аснове мадэляваных насавых гадзіннікаў.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Зліццё аддаленых часавых метак, калі іх зрух знаходзіцца ў дапушчальных межах, і павелічэнне лагічнага лічыльніка вышэй за значэнне аддаленага вузла.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Адхіленне аддаленых часавых метак, зрух якіх перавышае максімальны парог, пры захаванні лакальнага стану без змен.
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

  // Стварэнне гадзіннікавай сістэмы на аснове сістэмных насавых гадзіннікаў і абнаўленне базавых HlcTs.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Апісанне інтэрфейсаў

- `HlcTs`: змешаная лагічная часавая метка, якая складаецца з фізічных мілісекунд і лагічнага лічыльніка і падтрымлівае `tick` і `merge`.
- `WallClock`: характарыстыка крыніцы насавых гадзіннікаў у мілісекундах адлічваючы ад эпохі Unix; уключае сістэмныя насавыя гадзіннікі `SysWallClock` і тэставыя `MockWallClock`.
- `HlcClock`: аднаядзерная змешаная лагічная гадзіннікавая сістэма з праверкай зруху `max_drift_ms`, якая прапануе `system`, `new`, `now`, `observe`, `last` і `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: стандартнае максімальна дапушчальнае значэнне фізічнага зруху паміж гадзіннікамі вузлоў у мілісекундах.
- `HlcErr` і `HlcResult`: тыпы памылак, у тым ліку перавышэнне парогавых значэнняў зруху, перапаўненне лагічнага лічыльніка і недапушчальныя парогі зруху.

## Залежнасці

- [thiserror](https://crates.io/crates/thiserror)
