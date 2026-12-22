# hlc_clock

کتابخانه‌ای از ساعت‌های منطقی ترکیبیِ یکنواخت با قابلیت بررسی حد بالای انحراف فیزیکی.

درون یک هسته، امکان تولید زمان‌مُهرِ بدون قفل و کاملاً یکنواخت و همچنین ادغام علّی میان گره‌ها را فراهم می‌کند. هنگامی که ساعت دیواری سیستم متوقف یا عقب کشیده می‌شود، با تکیه بر شمارنده منطقی افزایش ترتیبیِ مرتب‌شدگی جزئی را حفظ می‌کند و زمانی که زمان فیزیکیِ دور از آستانه انحراف پیش‌فرض فراتر رود یا شمارنده منطقی سرریز شود، به‌روزرسانی وضعیت محلی را رد می‌کند.

## نمونه استفاده

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // ایجاد یک ساعت منطقی ترکیبی مبتنی بر ساعت دیواری شبیه‌سازی‌شده.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // ادغام زمان‌مُهرهای دور در محدوده آستانه انحراف و پیش‌برد شمارنده منطقی فراتر از زمان دور.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // رد کردن زمان‌مُهرهای دوری که از حداکثر آستانه انحراف فراتر می‌روند و باقی‌ماندن وضعیت محلی بدون تغییر.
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

  // ایجاد یک ساعت مبتنی بر ساعت دیواری سیستم و پیش‌برد HlcTs زیربنایی.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## توضیحات رابط

- `HlcTs`：زمان‌مُهر منطقی ترکیبی متشکل از میلی‌ثانیه فیزیکی و شمارنده منطقی که از `tick` و `merge` پشتیبانی می‌کند.
- `WallClock`：مشخصه منبع ساعت دیواری بر پایه میلی‌ثانیه‌های آغازین یونیکس؛ شامل ساعت دیواری سیستم `SysWallClock` و ساعت دیواری آزمایشی `MockWallClock` است.
- `HlcClock`：یک ساعت منطقی ترکیبیِ تک‌هسته‌ای با قابلیت بررسی انحراف `max_drift_ms` که `system`، `new`، `now`، `observe`، `last` و `max_drift_ms` را ارائه می‌دهد.
- `DEFAULT_MAX_DRIFT_MS`：حداکثر مقدار پیش‌فرض مجاز انحراف ساعت فیزیکی میان گره‌ها برحسب میلی‌ثانیه.
- `HlcErr` و `HlcResult`：انواع خطاهایی که مواردی مانند عبور از آستانه انحراف، سرریز شمارنده منطقی و آستانه انحراف نامعتبر را پوشش می‌دهند.

## وابستگی‌ها

- [thiserror](https://crates.io/crates/thiserror)
