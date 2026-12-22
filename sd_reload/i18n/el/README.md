# sd_reload

Βιβλιοθήκη γραμμένη αποκλειστικά σε Rust για ειδοποιήσεις systemd, ενεργοποίηση μέσω socket, σύλληψη σήματος, ευγενή εκκένωση και ζεστή αντικατάσταση επί τόπου.

Μηδενική εξάρτηση από τη C βιβλιοθήκη `libsystemd`, συμβατή με τις λειτουργίες διαχείρισης `Type=notify` και `ExecReload=kill -HUP $MAINPID`, ώστε μια υπηρεσία που βρίσκεται στο `/opt/bin` να μπορεί μετά την ατομική αντικατάσταση του εκτελέσιμου αρχείου να εκκενώσει με ασφάλεια τις εκκρεμείς αιτήσεις χωρίς απώλεια του `$MAINPID` και να μεταβαίνει επί τόπου στη νέα εικόνα.

## Χαρακτηριστικά

- Διαπλατφορμική αφηρημένη λειτουργία: το `GracefulReload` ενοποιεί τη διαχείριση σήματος, ειδοποιήσεων κατάστασης, περιγραφέων αναμονής και ζεστής αντικατάστασης επί τόπου· στο Linux χρησιμοποιείται το `LinuxReload`, ενώ στις υπόλοιπες πλατφόρμες χρησιμοποιείται προεπιλεγμένα το `WarnReload`, το οποίο εκδίδει προειδοποίηση και παραλείπει τη διαδικασία, ώστε να μπορούν αργότερα να ενσωματωθούν νέες υλοποιήσεις ανάλογα με τις ανάγκες.
- `sd_notify` αποκλειστικά σε Rust: υποστηρίζει κανονικές διαδρομές και αφηρημένα socket του Linux (με πρόθεμα `@`)· όταν δεν έχει οριστεί το `NOTIFY_SOCKET`, επιστρέφει αθόρυβα το `Ok(false)`.
- Πλήρεις ειδοποιήσεις κατάστασης: παρέχει τα `notify_ready`, `notify_reloading` (συμπεριλαμβανομένου του `MONOTONIC_USEC`), `notify_stopping`, `notify_status` και `notify_watchdog`.
- Ανάλυση ενεργοποίησης μέσω socket: επαληθεύει το `LISTEN_PID` και αναλύει τα `LISTEN_FDS` και `LISTEN_FDNAMES`.
- Ασύγχρονη και ασφαλής σύλληψη σήματος: συλλαμβάνει τα `SIGHUP` (επαναφόρτιση) και `SIGTERM`/`SIGINT` (διακοπή λειτουργίας), με προτεραιότητα της διακοπής έναντι της επαναφόρτισης.
- Πύλη ευγενούς εκκένωσης: το `DrainGate` απορρίπτει νέα καθήκοντα μετά την έναρξη της εκκένωσης και περιμένει μέχρι να απελευθερωθούν όλοι οι `DrainGuard` ή μέχρι να λήξει η προθεσμία· παρέχει τις μεθόδους συντονισμού `reload_with_drain` και `shutdown_with_drain`.
- Ζεστή αντικατάσταση επί τόπου: το `reexec` φορτώνει επί τόπου το νέο εκτελέσιμο αρχείο στο Unix μέσω του `execve`, διατηρώντας το PID της διεργασίας· σε περίπτωση αποτυχίας, επαναφέρει αυτόματα την πύλη εκκένωσης και αναφέρει ότι η υπηρεσία είναι έτοιμη.

## Διεπαφές

- `GracefulReload`, `LinuxReload` (μόνο για Linux), `WarnReload`, `PlatformReload`, `platform()`: διαπλατφορμικά χαρακτηριστικά ευγενούς επανεκκίνησης και προεπιλεγμένες στιγμιότυπες.
- `notify_raw(state)`, `notify_ready()`, `notify_reloading()`, `notify_stopping()`, `notify_status(text)`, `notify_watchdog()`: αποστολή μηνυμάτων ειδοποίησης systemd.
- `listen_fd_li()`, `parse_listen_env(pid_raw, fds_raw, names_raw, current_pid)`: ανάλυση των κληρονομημένων περιγραφέων αναμονής.
- `install()`, `poll()`, `take()`, `clear()`: εγγραφή και κατανάλωση των `Signal::Reload` / `Signal::Shutdown`.
- `DrainGate`, `DrainGuard`: έλεγχος της εισόδου νέων καθηκόντων και αναμονής για την ολοκλήρωση της εκκένωσης.
- `reexec(bin_path, arg_li)`: εκτελεί επί τόπου το νέο εκτελέσιμο αρχείο αφού επαληθεύσει ότι ο στόχος αρχείο υπάρχει.

## Παράδειγμα χρήσης

```rust
use std::{path::Path, time::Duration};

use sd_reload::{DrainGate, GracefulReload, Result, Signal, platform};

fn main() -> Result<()> {
  // Λήψη της υλοποίησης ευγενούς επανεκκίνησης για την τρέχουσα πλατφόρμα (στο Linux ενεργοποιείται το systemd, ενώ στις υπόλοιπες πλατφόρμες γίνεται υποχώρηση με προειδοποίηση)
  let reload = platform();
  reload.install_signals()?;
  let gate = DrainGate::new();
  let _ = reload.notify_ready()?;

  if let Some(guard) = gate.enter() {
    drop(guard);
  }

  // Εκτέλεση ευγενούς επαναφόρτισης ή εκκένωσης κατά τη διακοπή λειτουργίας ανάλογα με το σήμα
  if let Some(sig) = reload.take_signal() {
    match sig {
      Signal::Reload => {
        let _ = reload.reload_with_drain(
          &gate,
          Duration::from_secs(5),
          Path::new("/opt/bin/app"),
          &[],
          || Ok(()),
        );
      }
      Signal::Shutdown => {
        reload.shutdown_with_drain(&gate, Duration::from_secs(5))?;
      }
    }
  }
  Ok(())
}
```
