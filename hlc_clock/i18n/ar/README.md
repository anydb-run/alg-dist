# hlc_clock

مكتبة ساعة منطقية هجينة صاعدة أحاديًا مع تحقق من الحد الأعلى للانحراف الفيزيائي。

توفّر داخل نواة واحدة قدرات توليد طوابع زمنية خالية من الأقفال وصاعدة أحاديًا بصرامة، بالإضافة إلى دمج سببي عبر العقد. وعندما تتوقف ساعة النظام الجدارية أو تعود إلى الوراء، تعتمد على العدّاد المنطقي للحفاظ على تزايد الترتيب الجزئي، وترفض تحديث الحالة المحلية عندما يتجاوز الوقت الفيزيائي البعيد عتبة الانحراف المُحدَّدة مسبقًا أو عندما يفيض العدّاد المنطقي。

## مثال على الاستخدام

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // إنشاء ساعة منطقية هجينة تعتمد على ساعة جدارية محاكاة。
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // دمج الطوابع الزمنية البعيدة ضمن عتبة الانحراف، مع دفع العدّاد المنطقي ليتجاوز البعيد。
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // رفض الطوابع الزمنية البعيدة التي تتجاوز عتبة الانحراف القصوى، مع الإبقاء على الحالة المحلية دون تغيير。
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

  // إنشاء ساعة تعتمد على ساعة النظام الجدارية ودفع HlcTs الأساسية。
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## وصف الواجهات

- `HlcTs`: طابع زمني منطقي هجين يتكوّن من ملّي ثانية فيزيائية وعدّاد منطقي، ويدعم `tick` و`merge`。
- `WallClock`: سمة لمصدر ساعة جدارية بملّي ثانية من حقبة يونيكس، وتشمل `SysWallClock` المدمجة لساعة النظام الجدارية و`MockWallClock` المخصّصة للاختبار。
- `HlcClock`: ساعة منطقية هجينة أحادية النواة مزوّدة بتحقق من الانحراف `max_drift_ms`، وتوفّر `system` و`new` و`now` و`observe` و`last` و`max_drift_ms`。
- `DEFAULT_MAX_DRIFT_MS`: الحد الأقصى الافتراضي المسموح به لانحراف الساعة الفيزيائية بين العقد بملّي الثانية。
- `HlcErr` و`HlcResult`: تغطية أنواع أخطاء تشمل تجاوز عتبة الانحراف، وإفراط العدّاد المنطقي، وقيمة عتبة انحراف غير صالحة。

## التبعيات

- [thiserror](https://crates.io/crates/thiserror)
