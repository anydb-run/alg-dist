# cron_tick

Βιβλιοθήκη αποκλειστικά γραμμένη σε Rust για την ανάλυση εκφράσεων cron Γρηγοριανού ημερολογίου με 5 και 6 πεδία και τον υπολογισμό του χρόνου επόμενης εκτέλεσης.

Υλοποίηση βασισμένη σε ακριβείς ημερολογιακές πράξεις του Γρηγοριανού ημερολογίου και αναζήτηση με μάσκες bit, χωρίς εξάρτηση από εξωτερικές βιβλιοθήκες χρόνου ή στοιχεία βάσεων δεδομένων. Υποστηρίζει τα τυπικά 5 πεδία (λεπτό, ώρα, ημέρα, μήνας, εβδομάδα), τα 6 πεδία (δευτερόλεπτο, λεπτό, ώρα, ημέρα, μήνας, εβδομάδα), μακρο-συνώνυμα (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`), λίστες, διαστήματα, βήματα και θετικές/αρνητικές μετατοπίσεις ζώνης ώρας.

## Παράδειγμα χρήσης

```rust
use core::error::Error as StdError;

use cron_tick::{CronExpr, Error};

fn main() -> Result<(), Box<dyn StdError>> {
  // Ανάλυση έκφρασης cron 5 πεδίων για εργάσιμες ημέρες (Δευτέρα–Παρασκευή στις 09:30).
  let weekday = CronExpr::parse("30 9 * * 1-5")?;
  // 2026-01-01 00:00:00 UTC (Πέμπτη).
  let after = 1_767_225_600_i64;
  let utc_plus_8 = weekday.next_fire_sec(after, 8 * 3600)?;
  let utc_minus_5 = weekday.next_fire_sec(after, -5 * 3600)?;
  println!("weekday UTC+8: {utc_plus_8}, UTC-5: {utc_minus_5}");

  // Ανάλυση έκφρασης 6 πεδίων με πεδίο δευτερολέπτων και τυπικών μακρο-συνωνύμων.
  let with_sec = CronExpr::parse("15 0 0 * * *")?;
  let daily = CronExpr::parse("@daily")?;
  println!(
    "with_sec: {}, daily: {}",
    with_sec.next_fire_sec(after, 0)?,
    daily.next_fire_sec(after, 0)?
  );

  // Σχεδίαση για την 29η Φεβρουαρίου δίσεκτου έτους: μετάβαση από το 2024-02-29 στο 2028-02-29 με άλμα 4 ετών.
  let leap = CronExpr::parse("0 0 29 2 *")?;
  let next_leap = leap.next_fire_sec(1_709_164_800, 0)?;
  println!("next feb 29: {next_leap}");

  // Παράνομες εκφράσεις και μετατοπίσεις ζώνης ώρας εκτός ορίων επιστρέφουν δομημένα σφάλματα.
  if let Err(err) = CronExpr::parse("*/0 * * * *") {
    println!("parse err: {err}");
  }
  if let Err(Error::InvalidTz) = daily.next_fire_sec(after, 20 * 3600) {
    println!("tz rejected: invalid timezone offset");
  }
  Ok(())
}
```

## Περιγραφή διεπαφής

- `CronExpr::parse`: Αναλύει εκφράσεις cron 5 πεδίων, 6 πεδίων ή τυπικά μακρο-συνώνυμα.
- `CronExpr::next_fire_sec`: Υπολογίζει το επόμενο χρονικό σήμα εκτέλεσης (αυστηρά μεγαλύτερο από το βασικό) βάσει του βασικού χρονικού σημείου Unix σε δευτερόλεπτα και της μετατόπισης ζώνης ώρας (`[-43200, 50400]` δευτερόλεπτα).
- `Error` και `Result`: Καλύπτουν σφάλματα σύνταξης έκφρασης ή πεδίων εκτός ορίων (`InvalidExpr`) και σφάλματα μετατόπισης ζώνης ώρας εκτός ορίων (`InvalidTz`).

## Εξαρτήσεις

- [thiserror](https://crates.io/crates/thiserror)
