# hlc_clock

Физик хазайлтын дээд хязгаарыг шалгадаг монотон холимог логик цагны сан。

Нэг цөмийн дотор түгжээгүй, хатуу монотон цагийн тамга үүсгэх болон зангилаа хоорондын шалтгаан-өгөгдлийн холбоог нэгтгэх боломж олгоно. Системийн бодит цаг зогсох эсвэл ухрах үед логик тоолуурын тусламжтайгаар хэсэгчлэн эрэмбэлсэн өсөлтийг хадгалж, алсын талын физик цаг урьдчилан тогтоосон хазайлтын босгоноос давсан эсвэл логик тоолуур дүүрсэн үед орон нутгийн төлөвийг шинэчлэхээс татгалзана。

## Хэрэглээний жишээ

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Хуурамч бодит цагт суурилсан холимог логик цагийг үүсгэнэ。
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Хазайлтын босгоны доторх алсын талын цагийн тамгуудыг нэгтгэж, логик тоолуурыг алсын талын цагаас давхацтал ахиулна。
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Хамгийн их хазайлтын босгоноос давсан алсын талын цагийн тамгуудыг татгалзаж, орон нутгийн төлөвийг хэвээр хадгална。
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

  // Системийн бодит цагт суурилсан цагийг үүсгэж, суурь HlcTs-ийг ахиулна。
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Интерфейсийн тайлбар

- `HlcTs`：Физик миллисекунд болон логик тоолуураас бүрдэх холимог логик цагийн тамга бөгөөд `tick` болон `merge`-ийг дэмжинэ。
- `WallClock`：Unix эриний миллисекундэд суурилсан бодит цагийн эх үүсвэрийн шинж чанар бөгөөд системийн бодит цаг `SysWallClock` болон тестийн зориулалттай `MockWallClock`-ыг агуулна。
- `HlcClock`：`max_drift_ms` хазайлтын шалгалттай нэг цөмийн холимог логик цаг бөгөөд `system`, `new`, `now`, `observe`, `last` болон `max_drift_ms`-ийг санал болгоно。
- `DEFAULT_MAX_DRIFT_MS`：Зангилаа хоорондын физик цагны хазайлтын зөвшөөрөгдөх хамгийн их утга (миллисекундээр)。**
- `HlcErr` болон `HlcResult`：Хазайлтын босго давсан, логик тоолуур дүүрсэн, хазайлтын босгыг буруу тогтоосон зэрэг алдааны төрлүүдийг хамарна。

## Хамаарал

- [thiserror](https://crates.io/crates/thiserror)
