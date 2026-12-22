# hlc_clock

Leabharlann uaireadóireachta loighciúil mheasctha monatóireach le fíorú ar an teorainn uachtair drift fhisiceach.

Soláthraíonn sé giniúint stampa ama gan ghlas, atá monatóireach go docht, laistigh d'aonchroí amháin, chomh maith le cumas comhtháthaithe cúiseach trasnódach. Nuair a stopann nó a théann uaireadóir bhalla an chórais siar, braitheann sé ar chuntar loighciúil chun an t-ordú páirteach méadaitheach a choimeád, agus diúltaíonn sé an staid logánta a nuashonrú nuair a sháraíonn am fisiceach an chianoibre an tairseach drift réamhshocraithe nó nuair a thagann tuile ar an gcuntar loighciúil.

## Sampla úsáide

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Cruthaigh uaireadóir loighciúil mheasctha bunaithe ar uaireadóir bhalla bréagach.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Cumaisc stampa ama cianoibre laistigh den tairseach drift, agus cuir an cuntar loighciúil chun cinn chun an cianoibre a shárú.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Diúltaigh do stampa ama cianoibre a sháraíonn an tairseach drift uasta, agus fanann an staid logánta gan athrú.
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

  // Cruthaigh uaireadóir bunaithe ar uaireadóir bhalla an chórais agus cuir an HlcTs bunúsach chun cinn.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Cur síos ar an gcomhéadan

- `HlcTs`: stampa ama loighciúil mheasctha atá comhdhéanta de mhilleasoicindí fisiceacha agus de chuntar loighciúil, a thacaíonn le `tick` agus `merge`.
- `WallClock`: tréith fhoinse uaireadóra bhalla i milleasoicindí ó ré Unix, a chuimsíonn uaireadóir bhalla an chórais `SysWallClock` agus `MockWallClock` le haghaidh tástála.
- `HlcClock`: uaireadóir loighciúil mheasctha aonchroí le fíorú drift `max_drift_ms`, a sholáthraíonn `system`, `new`, `now`, `observe`, `last` agus `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: an líon millesoicindí is mó de dhrift fisiceach idir nóid a cheadaítear de réir réamhshocraithe.
- `HlcErr` agus `HlcResult`: clúdaíonn siad cineálacha earráide amhail sárú drift, tuile ar an gcuntar loighciúil agus tairseach drift neamhbhailí.

## Spleáchais

- [thiserror](https://crates.io/crates/thiserror)
