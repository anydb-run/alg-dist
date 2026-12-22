# cron_tick

Tamamen Rust ile yazılmış, 5 ve 6 alanlı Gregoryen takvim cron ifadelerini ayrıştıran ve bir sonraki tetikleme zamanını hesaplayan kütüphane.

Hassas Gregoryen takvim aritmetiği ve bit maskesi sorgulama temel alınarak geliştirilmiştir; harici zaman kütüphanelerine veya veritabanı bileşenlerine bağımlı değildir. Standart 5 alan (dakika, saat, gün, ay, hafta), 6 alan (saniye, dakika, saat, gün, ay, hafta), makro takma adları (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), listeler, aralıklar, adımlar ve pozitif/negatif saat dilimi sapmalarını destekler.

## Kullanım Örneği

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // 5 alanlı iş günü zamanlama ifadesini ayrıştırın (Pazartesi'den Cuma'ya 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (Perşembe).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Saniye alanı içeren 6 alanlı ifadeyi ve standart makro takma adlarını ayrıştırın.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Artık yıl olan 29 Şubat planı, 2024-02-29'dan 4 yıl atlayarak 2028-02-29'a geçer.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Geçersiz ifadeler ve sınır dışı saat dilimleri yapılandırılmış hata döndürür.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Arayüz Açıklaması

- `CronExpr::parse`: 5 alanlı, 6 alanlı veya standart makro takma adlı cron ifadelerini ayrıştırır.
- `CronExpr::next_fire_sec`: Referans Unix saniye düzeyindeki zaman damgasına ve saat dilimi sapmasına (`[-43200, 50400]` saniye) göre, referans zamandan kesinlikle daha sonraki bir sonraki tetikleme zaman damgasını hesaplar.
- `Error` ve `Result`: İfade söz dizimi veya alan sınırı hatalarını `InvalidExpr` ile saat dilimi sapması sınırı hatalarını `InvalidTz` kapsar.

## Bağımlılıklar

- [thiserror](https://crates.io/crates/thiserror)
