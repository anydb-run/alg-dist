# hlc_clock

Βιβλιοθήκη μονότονης μικτής λογικής χρονικής σήμανσης με επαλήθευση ορίου φυσικής απόκλισης.

Παρέχει σε επίπεδο ενός πυρήνα δημιουργία χρονοσημάνσεων χωρίς αποκλεισμούς, αυστηρά μονότονη λειτουργία και ικανότητα αιτιακής συγχώνευσης μεταξύ κόμβων. Όταν το χρονόμετρο του συστήματος σταματά ή γυρίζει πίσω, διατηρεί μια αυξανόμενη μερική διάταξη μέσω λογικού μετρητή και απορρίπτει την ενημέρωση της τοπικής κατάστασης όταν ο φυσικός χρόνος από απόσταση υπερβαίνει το προκαθορισμένο όριο απόκλισης ή όταν ο λογικός μετρητής υπερχειλίζει.

## Παράδειγμα χρήσης

```rust
use core::error::Error as StdError;

use hlc_clock::{DEFAULT_MAX_DRIFT_MS, HlcClock, HlcErr, HlcTs, MockWallClock};

fn main() -> Result<(), Box<dyn StdError>> {
  // Δημιουργία μικτής λογικής χρονικής σήμανσης βασισμένης σε προσομοιωμένο χρονόμετρο τοίχου.
  let wall = MockWallClock::new(1_000);
  let clock = HlcClock::new(wall, DEFAULT_MAX_DRIFT_MS)?;

  let t1 = clock.now()?;
  let t2 = clock.now()?;
  println!("local monotonic ticks: t1={t1:?}, t2={t2:?}");

  // Συγχώνευση χρονοσημάνσεων από απόσταση εντός του ορίου απόκλισης, με προώθηση του λογικού μετρητή πέρα από την απόσταση.
  let remote = HlcTs::new(1_200, 3);
  let merged = clock.observe(remote)?;
  println!("observed remote={remote:?} -> merged={merged:?}");

  // Απόρριψη χρονοσημάνσεων από απόσταση που υπερβαίνουν το μέγιστο όριο απόκλισης, με διατήρηση της τοπικής κατάστασης αμετάβλητης.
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

  // Δημιουργία χρονικής σήμανσης βασισμένης στο χρονόμετρο τοίχου του συστήματος και προώθηση του υποκείμενου HlcTs.
  let sys = HlcClock::system(DEFAULT_MAX_DRIFT_MS)?;
  let s1 = sys.now()?;
  let mut raw = s1;
  let s2 = raw.tick(s1.physical_ms);
  println!("system ts: s1={s1:?}, raw_tick={s2:?}");

  Ok(())
}
```

## Περιγραφή διεπαφών

- `HlcTs`: Μικτή λογική χρονοσήμανση που αποτελείται από φυσικά χιλιοστά του δευτερολέπτου και λογικό μετρητή, με υποστήριξη για `tick` και `merge`.
- `WallClock`: Χαρακτηριστικό πηγής χρονόμετρου τοίχου σε χιλιοστά του δευτερολέπτου από την εποχή Unix· περιλαμβάνει το ενσωματωμένο χρονόμετρο τοίχου του συστήματος `SysWallClock` και το δοκιμαστικό `MockWallClock`.
- `HlcClock`: Μονοπυρηνική μικτή λογική χρονική σήμανση με επαλήθευση απόκλισης `max_drift_ms`, που παρέχει `system`, `new`, `now`, `observe`, `last` και `max_drift_ms`.
- `DEFAULT_MAX_DRIFT_MS`: Προεπιλεγμένο μέγιστο επιτρεπόμενο χρονικό διάστημα απόκλισης φυσικών ρολογιών μεταξύ κόμβων, σε χιλιοστά του δευτερολέπτου.
- `HlcErr` και `HlcResult`: Καλύπτουν τύπους σφαλμάτων όπως υπέρβαση ορίου απόκλισης, υπερχείλιση λογικού μετρητή και μη έγκυρο όριο απόκλισης.

## Εξαρτήσεις

- [thiserror](https://crates.io/crates/thiserror)
