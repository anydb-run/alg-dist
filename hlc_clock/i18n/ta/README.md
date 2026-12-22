# hlc_clock

இயற்பியல் விலகல் மேல்வரம்பு சரிபார்ப்பு உடைய ஒற்றைத்திசைக் கலப்புத் தர்க்கக் கடிகார நூலகம்

ஒரே ஒரு கோரில் பூட்டு அற்ற, கடுமையான ஒரேத்திசை நேரமுத்திரை உருவாக்கமும் குறுக்கு-நோடு காரண ஒன்றிணைப்பும் ஆகியவற்றை வழங்குகிறது; அமைப்புச் சுவர் கடிகாரம் நிறுத்தம் அடைவோ பின்னோக்கம் அடைவோ என்ற போது தர்க்க எண்ணி மூலம் பகுதிவரிசை உயர்வைத் தக்கவைக்கிறது, தொலைநோடின் இயற்பியல் நேரம் முன்கூட்டிய விலகல் வரம்பைத் தாண்டவோ அல்லது தர்க்க எண்ணி மின்புழை அடையவோ என்ற போது உள்ளூர் நிலையைப் புதுப்பிப்பதை நிராகரிக்கிறது

## பயன்பாட்டு எடுத்துக்காட்டு

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // உருவகப்படுத்தப்பட்ட சுவர் கடிகார அடிப்படையிலான கலப்புத் தர்க்கக் கடிகாரத்தை உருவாக்குக
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // விலகல் வரம்புக்குள் உள்ள தொலைநோட நேரமுத்திரைகளை ஒருங்கிணைக்க; தர்க்க எண்ணி தொலைநோட நேரத்தை விட மேலே செல்லும்படி முன்னேற்றவும்
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // அதிகபட்ச விலகல் வரம்பைத் தாண்டும் தொலைநோட நேரமுத்திரைகளை நிராகரிக்க; உள்ளூர் நிலை மாறாமல் இருக்கும்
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

  // அமைப்புச் சுவர் கடிகார அடிப்படையிலான கடிகாரத்தை உருவாக்கி, அடிப்படை HlcTs-ஐ முன்னேற்றுக
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## இடைமுக விளக்கம்

- `HlcTs`: இயற்பியல் மில்லிவினாடிகள் மற்றும் தர்க்க எண்ணி ஆகியவற்றால் ஆன கலப்புத் தர்க்க நேரமுத்திரை; `tick` மற்றும் `merge` ஆகியவற்றை ஆதரிக்கிறது
- `WallClock`: Unix தொடக்ககால மில்லிவினாடிச் சுவர் கடிகார மூல அடையாளம்; உள்ளமைப்பு அமைப்புச் சுவர் கடிகாரம் `SysWallClock` மற்றும் சோதனைக்குரிய `MockWallClock` ஆகியவற்றை உள்ளடக்கியது
- `HlcClock`: `max_drift_ms` விலகல் சரிபார்ப்பு உடைய ஒற்றை-கோர் கலப்புத் தர்க்கக் கடிகாரம்; `system`, `new`, `now`, `observe`, `last` மற்றும் `max_drift_ms` ஆகியவற்றை வழங்குகிறது
- `DEFAULT_MAX_DRIFT_MS`: நோடுகளுக்கு இடையே அனுமதிக்கப்படும் இயற்பியல் கடிகார விலகலின் இயல்புநிலை அதிகபட்ச மில்லிவினாடிகள்
- `HlcErr` மற்றும் `HlcResult`: விலகல் வரம்பு மீறல், தர்க்க எண்ணி மின்புழை மற்றும் தவறான விலகல் வரம்ப

## சார்புகள்

- [thiserror](https://crates.io/crates/thiserror)
