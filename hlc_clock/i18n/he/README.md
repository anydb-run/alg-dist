# hlc_clock

ספריית שעונים לוגיים־מעורבים מונוטוניים עם בדיקת גבול עליון לסטייה פיזית.

במסגרת ליבה יחידה מספקת יצירת חותמות זמן ללא נעילה ומונוטונית במדויק, לצד יכולת מיזוג סיבתי בין צמתים. כאשר שעון הקיר של המערכת עוצר או נסוך לאחור, מסתמכת על סופר לוגי לשמירה על עלייה בסדר חלקי; וכאשר הזמן הפיזי המרוחק חורג מהסף המקדים לסטייה או שהסופר הלוגי מתמלא, דוחה את עדכון המצב המקומי.

## דוגמאות שימוש

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // יצירת שעון לוגי־מעורב המבוסס על שעון קיר מדומה.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // מיזוג חותמת זמן מרוקה שבסך הסטייה; הקדמת הסופר הלוגי מעבר לזמן המרוקה.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // דחיית חותמת זמן מרוקה החורגת מהסף העליון לסטייה; המצב המקומי נשאר ללא שינוי.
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

  // יצירת שעון המבוסס על שעון הקיר של המערכת והקדמת HlcTs הבסיסי.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## תיאור הממשק

- `HlcTs`: חותמת זמן לוגית־מעורבת המורכבת ממילישניות פיזיות ומסופר לוגי; תומכת ב־`tick` ו־`merge`.
- `WallClock`: מאפיין מקור שעון קיר במילישניות מהעידן של Unix; כולל `SysWallClock` לשעון קיר של המערכת ו־`MockWallClock` לצורכי בדיקה.
- `HlcClock`: שעון לוגי־מעורב חד־ליבה עם בדיקת סטייה של `max_drift_ms`; מספק את `system`, `new`, `now`, `observe`, `last` ו־`max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: מספר המילישניות המרבי המותר כברירת מחדל לסטייה בין שעוני הצמתים.
- `HlcErr` ו־`HlcResult`: סוגי שגיאה הכוללים חריגה מסף הסטייה, התמלאות הסופר הלוגי וסף סטייה בלתי־חוקי.

## תלותים

- [thiserror](https://crates.io/crates/thiserror)
