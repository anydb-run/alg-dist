# hlc_clock

ფიზიკური დრიფტის ზედა ზღვრის შემოწმების მქონე მონოტონური შერეული ლოგიკური საათის ბიბლიოთეკა.

ერთ ბირთვში უზრუნველყოფს ბლოკირების გარეშე, მკაცრად მონოტონური დროის ნიშნების გენერირებასა და კვანძებს შორის მიზეზობრივი შერწყმის შესაძლებლობას. როდესაც სისტემის კედლის საათი ჩერდება ან უკან ბრუნდება, ლოგიკური მრიცხველის მეშვეობით ინარჩუნებს ნაწილობრივ დალაგებულ ზრდას და, როცა შორეული ფიზიკური დრო წინასწარ დაყენებულ დრიფტის ზღვარს აღემატება ან ლოგიკური მრიცხველი გადაივსება, ადგილობრივი მდგომარეობის განახლებას უარყოფს.

## გამოყენების მაგალითი

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // შექმენით სიმულირებული კედლის საათზე დაფუძნებული შერეული ლოგიკური საათი.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // შეაერთეთ დრიფტის ზღვრის ფარგლებში მყოფი შორეული დროის ნიშნები; ლოგიკური მრიცხველი შორეულს აღემატება.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // უარყავით მაქსიმალური დრიფტის ზღვარს აღემატებული შორეული დროის ნიშნები და ადგილობრივი მდგომარეობა უცვლელი დარჩეს.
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

  // შექმენით სისტემის კედლის საათზე დაფუძნებული საათი და წაიყვანეთ ქვედა დონის HlcTs წინ.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## ინტერფეისის აღწერა

- `HlcTs`: ფიზიკური მილიწამებისა და ლოგიკური მრიცხველისგან შემდგარი შერეული ლოგიკური დროის ნიშანი, მხარს უჭერს `tick`-სა და `merge`-ს.
- `WallClock`: Unix ეპოქის მილიწამებში კედლის საათის წყაროს ტრეიტი; მოიცავს სისტემის კედლის საათს `SysWallClock`-სა და სატესტო `MockWallClock`-ს.
- `HlcClock`: ერთბირთვიანი შერეული ლოგიკური საათი `max_drift_ms` დრიფტის შემოწმებით, გთავაზობთ `system`, `new`, `now`, `observe`, `last` და `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: კვანძებს შორის ფიზიკური საათების დრიფტის ნაგულისხმევი მაქსიმალური მილიწამები.
- `HlcErr` და `HlcResult`: მოიცავს დრიფტის ზღვრის გადაჭარბების, ლოგიკური მრიცხველის გადავსებისა და არასწორი დრიფტის ზღვრის ტიპის შეცდომებს.

## დამოკიდებულებები

- [thiserror](https://crates.io/crates/thiserror)
