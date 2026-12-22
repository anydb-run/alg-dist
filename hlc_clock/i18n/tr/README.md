# hlc_clock

Fiziksel kayma üst sınırı denetimine sahip monoton karışık mantıksal saat kütüphanesi.

Tek çekirdek içinde kilitsiz, kesin monoton zaman damgası oluşturma ve düğümler arası nedensel birleştirme yetenekleri sunar. Sistem duvar saati durduğunda veya geri alındığında mantıksal sayaçlara dayanarak kısmi sıralamanın artmasını sürdürür; uzak fiziksel zaman önceden ayarlanmış kayma eşiğini aştığında veya mantıksal sayaç taştığında yerel durumun güncellenmesini reddeder.

## Kullanım örneği

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Simüle edilmiş duvar saatine dayalı bir karışık mantıksal saat oluşturun.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Kayma eşiği dahilindeki uzak zaman damgalarını birleştirin, mantıksal sayacı uzak zamanın ötesine ilerletin.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Maksimum kayma eşiğini aşan uzak zaman damgalarını reddedin ve yerel durumu değiştirmeyin.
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

  // Sistem duvar saatine dayalı bir saat oluşturun ve alttaki HlcTs'yi ilerletin.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Arayüz açıklaması

- `HlcTs`: Fiziksel milisaniye ve mantıksal sayaçtan oluşan, `tick` ve `merge` işlemlerini destekleyen karışık mantıksal zaman damgası.
- `WallClock`: Unix dönemi milisaniye duvar saati kaynağı özelliği; dahili sistem duvar saati `SysWallClock` ve test için `MockWallClock` içerir.
- `HlcClock`: `max_drift_ms` kayma denetimine sahip tek çekirdekli karışık mantıksal saat; `system`, `new`, `now`, `observe`, `last` ve `max_drift_ms` yöntemlerini sunar.
- `DEFAULT_MAX_DRIFT_MS`: Düğümler arası fiziksel saat kayması için varsayılan olarak izin verilen maksimum milisaniye değeri.
- `HlcErr` ve `HlcResult`: Kayma sınırı aşımı, mantıksal sayaç taşması ve geçersiz kayma eşiği gibi hata türlerini kapsar.

## Bağımlılıklar

- [thiserror](https://crates.io/crates/thiserror)
