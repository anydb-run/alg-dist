//! Single-core `!Send` graceful in-flight task drain gate with async notification.

use core::{
  cell::{Cell, RefCell},
  future::Future,
  pin::Pin,
  task::{Context, Poll, Waker},
};
use std::rc::Rc;

use crate::error::{Error, Result};

struct DrainInner {
  draining: Cell<bool>,
  in_flight: Cell<usize>,
  waker_li: RefCell<Vec<Waker>>,
  draining_waker_li: RefCell<Vec<Waker>>,
}

impl DrainInner {
  fn wake_all(&self) {
    let mut li = self.waker_li.borrow_mut();
    for waker in li.drain(..) {
      waker.wake();
    }
  }

  fn wake_draining(&self) {
    let mut li = self.draining_waker_li.borrow_mut();
    for waker in li.drain(..) {
      waker.wake();
    }
  }

  fn finish_one(&self) {
    let cur = self.in_flight.get();
    if cur > 0 {
      let next = cur - 1;
      self.in_flight.set(next);
      if next == 0 && self.draining.get() {
        self.wake_all();
      }
    }
  }
}

/// Single-core `!Send` drain gate that refuses new work during reload/stop and
/// notifies async waiters when active guards drop to zero.
#[derive(Clone)]
pub struct DrainGate {
  inner: Rc<DrainInner>,
}

impl Default for DrainGate {
  fn default() -> Self {
    Self::new()
  }
}

impl DrainGate {
  /// Creates an open gate accepting new work.
  pub fn new() -> Self {
    Self {
      inner: Rc::new(DrainInner {
        draining: Cell::new(false),
        in_flight: Cell::new(0),
        waker_li: RefCell::new(Vec::new()),
        draining_waker_li: RefCell::new(Vec::new()),
      }),
    }
  }

  /// Acquires one in-flight guard unless the gate has begun draining.
  pub fn enter(&self) -> Option<DrainGuard> {
    if self.inner.draining.get() {
      return None;
    }
    self.inner.in_flight.set(self.inner.in_flight.get() + 1);
    Some(DrainGuard {
      inner: Rc::clone(&self.inner),
    })
  }

  /// Transitions the gate into draining state so subsequent `enter` calls return `None`.
  pub fn begin_drain(&self) {
    self.inner.draining.set(true);
    self.inner.wake_draining();
    if self.inner.in_flight.get() == 0 {
      self.inner.wake_all();
    }
  }

  /// Re-opens the gate (for example when a reload preflight fails and the old process stays up).
  pub fn cancel_drain(&self) {
    self.inner.draining.set(false);
  }

  /// Returns `true` once draining has started.
  #[inline]
  pub fn is_draining(&self) -> bool {
    self.inner.draining.get()
  }

  /// Number of active [`DrainGuard`] handles currently held.
  #[inline]
  pub fn in_flight(&self) -> usize {
    self.inner.in_flight.get()
  }

  /// Checks whether all in-flight guards have completed without blocking.
  pub fn try_drained(&self) -> Result<()> {
    let remaining = self.inner.in_flight.get();
    if remaining == 0 {
      Ok(())
    } else {
      Err(Error::DrainTimeout { remaining })
    }
  }

  /// Begins draining and returns a future resolving when `in_flight()` reaches zero.
  pub fn drained(&self) -> DrainFut {
    self.begin_drain();
    DrainFut {
      inner: Rc::clone(&self.inner),
    }
  }

  /// Returns a future resolving as soon as this gate enters the draining state.
  pub fn wait_draining(&self) -> impl Future<Output = ()> + 'static {
    DrainingFut {
      inner: Rc::clone(&self.inner),
    }
  }
}

struct DrainingFut {
  inner: Rc<DrainInner>,
}

impl Future for DrainingFut {
  type Output = ();

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    if self.inner.draining.get() {
      return Poll::Ready(());
    }
    let waker = cx.waker();
    let mut li = self.inner.draining_waker_li.borrow_mut();
    if !li.iter().any(|existing| existing.will_wake(waker)) {
      li.push(waker.clone());
    }
    Poll::Pending
  }
}

/// Future returned by [`DrainGate::drained`].
pub struct DrainFut {
  inner: Rc<DrainInner>,
}

impl Future for DrainFut {
  type Output = ();

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    if self.inner.in_flight.get() == 0 {
      return Poll::Ready(());
    }
    let waker = cx.waker();
    let mut li = self.inner.waker_li.borrow_mut();
    if !li.iter().any(|existing| existing.will_wake(waker)) {
      li.push(waker.clone());
    }
    Poll::Pending
  }
}

/// RAII token representing one active in-flight unit of work.
pub struct DrainGuard {
  inner: Rc<DrainInner>,
}

impl Drop for DrainGuard {
  fn drop(&mut self) {
    self.inner.finish_one();
  }
}
