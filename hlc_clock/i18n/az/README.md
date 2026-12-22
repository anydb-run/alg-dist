# hlc_clock

Fiziki sürüşmənin yuxarı həddinin yoxlanmasına malik monoton qarışıq logiki saat kitabxanası.

Bir nüvə daxilində kilidsiz, ciddi monoton zaman damğalarının yaradılmasını və düyünlərarası səbəbiyyət birləşdirməsini təmin edir. Sistemin divar saatı dayananda və ya geri çevriləndə lojik sayğac vasitəsilə qismən ardıcıllığın artmasını qoruyur; uzaqdakı fiziki vaxt əvvəlcədən təyin olunmuş sürüşmə həddini aşdıqda və ya lojik sayğac daşdıqda isə yerli vəziyyətin yenilənməsini rədd edir.

## İstifadə nümunəsi

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Simulyasiya edilmiş divar saatına əsaslanan qarışıq logiki saat yaradın.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Sürüşmə həddi daxilində olan uzaqdakı zaman damğalarını birləşdirin və lojik sayğacı uzaqdakı vaxtdan ötürəcək qədər irəlilədin.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Maksimum sürüşmə həddini aşan uzaqdakı zaman damğalarını rədd edin və yerli vəziyyəti dəyişmədən saxlayın.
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

  // Sistem divar saatına əsaslanan saat yaradın və altındakı HlcTs-ni irəlilədin.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Arayüz izahı

- `HlcTs`: Fiziki millisaniyə və lojik sayğacdən ibarət qarışıq logiki zaman damğasıdır; `tick` və `merge` əməliyyatlarını dəstəkləyir.
- `WallClock`: Unix epoxası millisaniyələri əsasında divar saatı mənbəyinin xüsusiyyətidir; daxilində sistem divar saatı `SysWallClock` və sınaq üçün `MockWallClock` mövcuddur.
- `HlcClock`: `max_drift_ms` sürüşmə yoxlamasına malik birnüvəli qarışıq logiki saatdır; `system`, `new`, `now`, `observe`, `last` və `max_drift_ms` metodlarını təqdim edir.
- `DEFAULT_MAX_DRIFT_MS`: Düyünlərarası fiziki saat sürüşməsinə icazə verilən default maksimum millisaniyə dəyəridir.
- `HlcErr` və `HlcResult`: Sürüşmə həddinin aşılması, lojik sayğacın daşması və qeyri-qanuni sürüşmə həddi kimi xəta növlərini əhatə edir.

## Asılılıqlar

- [thiserror](https://crates.io/crates/thiserror)
