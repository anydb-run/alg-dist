# hlc_clock

فزیکل ڈرفٹ کی بالائی حد کی جانچ کے حامل ایک مونوٹونک مکسڈ لاجیکل کلک لائبریری۔

ایک ہی کور کے اندر بغیر قفل کے سختی سے مونوٹونک ٹائم اسٹیمپز بنانے اور مختلف نوڈز کے سببی تعلق کو ضم کرنے کی صلاحیت فراہم کرتی ہے۔ جب سسٹم کا وال کلک رکتا یا پیچھے چلا جاتا ہے تو یہ لاجیکل کاؤنٹر کے ذریعے جزوی ترتیب میں اضافہ برقرار رکھتی ہے، اور جب دور دراز نوڈ کا فزیکل وقت طے شدہ ڈرفٹ حد سے تجاوز کرے یا لاجیکل کاؤنٹر اوورفلو ہو جائے تو مقامی اسٹیٹ کو اپ ڈیٹ کرنے سے انکار کر دیتی ہے۔

## استعمال کا نمونہ

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // نقلی وال کلک پر مبنی مکسڈ لاجیکل کلک بنائیں۔
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // ڈرفٹ کی مقررہ حد کے اندر دور دراز نوڈ کے ٹائم اسٹیمپس ضم کریں، اور لاجیکل کاؤنٹر کو دور دراز نوڈ سے آگے بڑھائیں۔
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // زیادہ سے زیادہ ڈرفٹ حد سے تجاوز کرنے والے دور دراز نوڈ کے ٹائم اسٹیمپس سے انکار کریں، اور مقامی اسٹیٹ کو بدستور برقرار رکھیں۔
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

  // سسٹم وال کلک پر مبنی کلک بنائیں اور اس کے تحت موجود HlcTs کو آگے بڑھائیں۔
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## انٹرفیس کی وضاحت

- `HlcTs`: فزیکل ملی سیکنڈز اور لاجیکل کاؤنٹر پر مشتمل مکسڈ لاجیکل ٹائم اسٹیمپ، جو `tick` اور `merge` کو سپورٹ کرتا ہے۔
- `WallClock`: یونکس ایپوک کے ملی سیکنڈز پر مبنی وال کلک کا ماخذ، جس میں بطور داخلی عمل سسٹم وال کلک `SysWallClock` اور ٹیسٹنگ کے لیے `MockWallClock` شامل ہیں۔
- `HlcClock`: `max_drift_ms` ڈرفٹ جانچ کے حامل ایک ہی کور کی مکسڈ لاجیکل کلک، جو `system`، `new`، `now`، `observe`، `last` اور `max_drift_ms` فراہم کرتی ہے۔
- `DEFAULT_MAX_DRIFT_MS`: نوڈز کے درمیان فزیکل کلکس کے ڈرفٹ کی طے شدہ زیادہ سے زیادہ قابلِ اجازت مدت ملی سیکنڈز میں۔
- `HlcErr` اور `HlcResult`: ڈرفٹ کی حد سے تجاوز، لاجیکل کاؤنٹر اوورفلو اور غیر قانونی ڈرفٹ حد جیسے اقسام کے ایررز کو کور کرتے ہیں۔

## انحصارات

- [thiserror](https://crates.io/crates/thiserror)
