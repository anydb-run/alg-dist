# hlc_clock

భౌతిక డ్రిఫ్ట్ ఎగువ సీమ ధృవీకరణతో కూడిన మోనోటోనిక్ హైబ్రిడ్ లాజికల్ క్లాక్ లైబ్రరీ.

ఒకే కోర్‌లో లాక్-రహితమైన, కఠినంగా మోనోటోనిక్ టైమ్‌స్టాంప్ సృష్టి మరియు క్రాస్-నోడ్ కారణాత్మక విలీన సామర్థ్యాన్ని అందిస్తుంది. సిస్టమ్ వాల్-క్లాక్ ఆగిపోయినప్పుడు లేదా వెనక్కి తిరిగినప్పుడు లాజికల్ కౌంటర్‌ను ఆధారంగా చేసుకుని పార్షియల్ ఆర్డర్ పెరుగుదలను నిలబెట్టుకుంటుంది; దూరస్థ భౌతిక సమయం ముందుగా నిర్దేశించిన డ్రిఫ్ట్ థ్రెషోల్డ్‌ను మించినప్పుడు లేదా లాజికల్ కౌంటర్ ఓవర్‌ఫ్లో అయినప్పుడు స్థానిక స్థితిని నవీకరించడాన్ని తిరస్కరిస్తుంది.

## ఉపయోగ ఉదాహరణ

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // సిమ్యులేటెడ్ వాల్-క్లాక్ ఆధారంగా హైబ్రిడ్ లాజికల్ క్లాక్‌ను సృష్టించండి.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // డ్రిఫ్ట్ థ్రెషోల్డ్ లోపల ఉన్న దూరస్థ టైమ్‌స్టాంప్‌లను విలీనం చేయండి, లాజికల్ కౌంటర్ దూరస్థ సమయాన్ని అధిగమించేలా ముందుకు సాగుతుంది.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // గరిష్ఠ డ్రిఫ్ట్ థ్రెషోల్డ్‌ను మించిన దూరస్థ టైమ్‌స్టాంప్‌లను తిరస్కరించండి, స్థానిక స్థితి మారకుండా ఉంటుంది.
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

  // సిస్టమ్ వాల్-క్లాక్ ఆధారంగా క్లాక్‌ను సృష్టించి, అంతర్లీన HlcTsను ముందుకు సాగించండి.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## ఇంటర్‌ఫేస్ వివరణ

- `HlcTs`: భౌతిక మిల్లీసెకన్లు మరియు లాజికల్ కౌంటర్‌తో రూపొందిన హైబ్రిడ్ లాజికల్ టైమ్‌స్టాంప్; `tick` మరియు `merge`‌లకు మద్దతు ఇస్తుంది.
- `WallClock`: Unix ఎపోక్ మిల్లీసెకన్ల వాల్-క్లాక్ మూల లక్షణం; సిస్టమ్ వాల్-క్లాక్ `SysWallClock` మరియు పరీక్షల కోసం `MockWallClock` అంతర్నిర్మితంగా ఉన్నాయి.
- `HlcClock`: `max_drift_ms` డ్రిఫ్ట్ ధృవీకరణతో కూడిన ఒకే-కోర్ హైబ్రిడ్ లాజికల్ క్లాక్; `system`, `new`, `now`, `observe`, `last` మరియు `max_drift_ms`‌ను అందిస్తుంది.
- `DEFAULT_MAX_DRIFT_MS`: డిఫాల్ట్‌గా అనుమతించబడే నోడ్‌ల మధ్య గరిష్ఠ భౌతిక క్లాక్ డ్రిఫ్ట్ మిల్లీసెకన్ల సంఖ్య.
- `HlcErr` మరియు `HlcResult`: డ్రిఫ్ట్ పరిమితి మించడం, లాజికల్ కౌంటర్ ఓవర్‌ఫ్లో మరియు అక్రమ డ్రిఫ్ట్ థ్రెషోల్డ్ వంటి దోష రకాలను కవర్ చేస్తాయి.

## ఆధారాలు

- [thiserror](https://crates.io/crates/thiserror)
