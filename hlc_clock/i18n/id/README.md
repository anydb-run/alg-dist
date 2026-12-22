# hlc_clock

Pustaka jam logika campuran monotonik dengan verifikasi batas atas drift fisik.

Menyediakan pembuatan timestamp tanpa kunci yang monotonik secara ketat dan kemampuan penggabungan kausal lintas node dalam satu core. Ketika jam dinding sistem berhenti atau mundur, penghitung logika digunakan untuk mempertahankan urutan parsial yang meningkat, dan pembaruan status lokal ditolak ketika waktu fisik dari node jauh melebihi ambang batas drift yang telah ditetapkan atau penghitung logika mengalami overflow.

## Contoh penggunaan

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Membuat jam logika campuran berdasarkan jam dinding simulasi.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Menggabungkan timestamp dari node jauh yang berada dalam ambang batas drift; penghitung logika ditingkatkan melampaui timestamp jauh.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Menolak timestamp dari node jauh yang melebihi ambang batas drift maksimum, dan status lokal tetap tidak berubah.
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

  // Membuat jam berdasarkan jam dinding sistem dan meningkatkan HlcTs yang mendasarinya.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Deskripsi antarmuka

- `HlcTs`: Timestamp logika campuran yang terdiri dari milidetik fisik dan penghitung logika, mendukung `tick` dan `merge`.
- `WallClock`: Trait sumber jam dinding milidetik era Unix, mencakup `SysWallClock` untuk jam dinding sistem dan `MockWallClock` untuk pengujian.
- `HlcClock`: Jam logika campuran single-core dengan verifikasi drift `max_drift_ms`, menyediakan `system`, `new`, `now`, `observe`, `last`, dan `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: Jumlah milidetik drift maksimum yang diizinkan antar jam fisik node secara default.
- `HlcErr` dan `HlcResult`: Menangani berbagai jenis kesalahan, seperti drift yang melebihi batas, overflow penghitung logika, dan ambang batas drift yang tidak valid.

## Ketergantungan

- [thiserror](https://crates.io/crates/thiserror)
