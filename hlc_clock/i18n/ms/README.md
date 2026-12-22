# hlc_clock

Pustaka jam logik campuran monotonik yang menyokong pengesahan had atas hanyutan fizikal.

Menjana cap masa tanpa kunci yang monotonik secara ketat dan menggabungkan hubungan sebab-akibat merentasi nod dalam satu teras. Apabila jam dinding sistem terhenti atau diputar balik, ia bergantung pada kaunter logik untuk mengekalkan peningkatan separa tertib, dan menolak kemas kini status setempat apabila masa fizikal jauh melebihi ambang hanyutan yang ditetapkan atau kaunter logik melimpah.

## Contoh penggunaan

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Cipta jam logik campuran berasaskan jam dinding simulasi.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Gabungkan cap masa jauh dalam had ambang hanyutan, dan tingkatkan kaunter logik melebihi cap masa jauh.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Tolak cap masa jauh yang melebihi ambang hanyutan maksimum, dan kekalkan status setempat tanpa perubahan.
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

  // Cipta jam berasaskan jam dinding sistem dan tingkatkan HlcTs asas.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Penerangan antara muka

- `HlcTs`: Cap masa logik campuran yang terdiri daripada milisaat fizikal dan kaunter logik, menyokong `tick` dan `merge`.
- `WallClock`: Ciri sumber jam dinding milisaat era Unix, merangkumi jam dinding sistem `SysWallClock` dan `MockWallClock` untuk ujian.
- `HlcClock`: Jam logik campuran teras tunggal dengan pengesahan hanyutan `max_drift_ms`, menyediakan `system`, `new`, `now`, `observe`, `last` dan `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: Bilangan milisaat hanyutan jam fizikal maksimum antara nod yang dibenarkan secara lalai.
- `HlcErr` dan `HlcResult`: Merangkumi jenis ralat seperti hanyutan melebihi had, kaunter logik melimpah, dan ambang hanyutan yang tidak sah.

## Kebergantungan

- [thiserror](https://crates.io/crates/thiserror)
