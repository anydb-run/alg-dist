//! Adaptive per-slot scheduling demo: acquire lease, report first-byte TTFT, handle 429 cooldown, and read snapshots
//!
//! cargo run -p auto_conc --example sim

use std::{
  num::NonZeroU16,
  rc::Rc,
  thread::{self, Thread},
  time::Duration,
};

use auto_conc::{Acquire, Cfg, Hub, Outcome, Prio, SlotSet};
use hio_exec::Executor;
use hio_trait::{IoDriver, IoResult, RemoteWake};

#[derive(Clone)]
struct ParkWake(Thread);

impl RemoteWake for ParkWake {
  fn wake(&self) -> IoResult<()> {
    self.0.unpark();
    Ok(())
  }
}

struct ParkDriver(Thread);

impl IoDriver for ParkDriver {
  type Wake = ParkWake;

  fn flush_submit(&self) -> IoResult<usize> {
    Ok(0)
  }

  fn submit_wait(&self, timeout: Option<Duration>) -> IoResult<usize> {
    match timeout {
      Some(dur) => thread::park_timeout(dur),
      None => thread::park(),
    }
    Ok(0)
  }

  fn local_wake(&self) -> Self::Wake {
    ParkWake(self.0.clone())
  }
}

fn main() {
  let exec = Executor::new(Rc::new(ParkDriver(thread::current())));
  let _ = exec.try_block_on(async {
    let hub = Hub::with_cfg(
      2,
      Cfg {
        max_conc: NonZeroU16::new(64).unwrap(),
        ..Cfg::default()
      },
    );
    let mut avoid = SlotSet::new(2);

    // Acquire first healthy slot with default New priority
    if let Acquire::Lease(mut lease) = hub.acquire(Prio::New, &avoid).await {
      let slot = lease.slot();
      // Feed TTFT right after the first response data chunk arrives
      lease.on_first_byte(Duration::from_millis(120));
      // Simulate upstream 429 on this slot and capture suggested cooldown
      let wait = lease.settle(Outcome::Congest {
        severity: 1.0,
        retry_after: Some(Duration::from_millis(50)),
        tok: 0,
      });
      avoid.set(slot);
      println!("slot {slot} backed off, cool={wait:?}");
    }

    // Retry avoids the cooled slot and picks the remaining slot immediately
    if let Acquire::Lease(mut lease) = hub.acquire(Prio::Retry, &avoid).await {
      let slot = lease.slot();
      lease.on_first_byte(Duration::from_millis(90));
      lease.settle(Outcome::Ok { tok: 420 });
      println!("retry succeeded on slot {slot}");
    }

    let snap = hub.snap();
    println!("peak={} cap={} tok={}", snap.peak, snap.cap, snap.tok);
  });
}
