use core::{
  cell::Cell,
  future::Future,
  pin::{Pin, pin},
  task::{Context, Poll, RawWaker, RawWakerVTable, Waker},
};
use std::{env, fs, path::Path, process, rc::Rc, time::Duration};

use aok::{OK, Void};
use sd_reload::{
  DrainGate, Error, GracefulReload, Signal, WarnReload, clear, install, notify_ready,
  notify_reloading, notify_status, notify_stopping, parse_listen_env, platform, poll, reexec, take,
};

#[ctor::ctor(unsafe)]
fn init() {
  log_init::init();
}

fn counting_waker() -> (Waker, Rc<Cell<usize>>) {
  fn clone_fn(ptr: *const ()) -> RawWaker {
    // SAFETY: `ptr` came from `Rc::into_raw`.
    let rc = unsafe { Rc::from_raw(ptr.cast::<Cell<usize>>()) };
    let cloned = Rc::clone(&rc);
    let _ = Rc::into_raw(rc);
    RawWaker::new(Rc::into_raw(cloned).cast(), &VTABLE)
  }
  fn wake_fn(ptr: *const ()) {
    // SAFETY: `ptr` came from `Rc::into_raw` with an owned ref.
    let rc = unsafe { Rc::from_raw(ptr.cast::<Cell<usize>>()) };
    rc.set(rc.get() + 1);
  }
  fn wake_by_ref_fn(ptr: *const ()) {
    // SAFETY: `ptr` points to a live `Cell<usize>`.
    let cell = unsafe { &*ptr.cast::<Cell<usize>>() };
    cell.set(cell.get() + 1);
  }
  fn drop_fn(ptr: *const ()) {
    // SAFETY: `ptr` came from `Rc::into_raw` with an owned ref.
    unsafe {
      drop(Rc::from_raw(ptr.cast::<Cell<usize>>()));
    }
  }
  static VTABLE: RawWakerVTable = RawWakerVTable::new(clone_fn, wake_fn, wake_by_ref_fn, drop_fn);
  let cnt = Rc::new(Cell::new(0_usize));
  let raw = RawWaker::new(Rc::into_raw(Rc::clone(&cnt)).cast(), &VTABLE);
  // SAFETY: `VTABLE` upholds all `RawWaker` ownership rules.
  (unsafe { Waker::from_raw(raw) }, cnt)
}

fn poll_with<F: Future>(fut: Pin<&mut F>, waker: &Waker) -> Poll<F::Output> {
  fut.poll(&mut Context::from_waker(waker))
}

#[test]
fn drain_gate_async_wakes_without_locks() -> Void {
  let gate = DrainGate::new();
  let g1 = gate.enter().expect("open gate must accept work");
  let g2 = gate.enter().expect("open gate must accept second task");
  assert_eq!(gate.in_flight(), 2);

  let (waker, wake_cnt) = counting_waker();
  let mut fut = pin!(gate.drained());
  assert!(gate.is_draining());
  assert!(gate.enter().is_none());
  assert!(matches!(
    gate.try_drained(),
    Err(Error::DrainTimeout { remaining: 2 })
  ));
  assert!(poll_with(fut.as_mut(), &waker).is_pending());
  assert_eq!(wake_cnt.get(), 0);

  drop(g1);
  assert_eq!(gate.in_flight(), 1);
  assert_eq!(wake_cnt.get(), 0);
  assert!(poll_with(fut.as_mut(), &waker).is_pending());

  drop(g2);
  assert_eq!(gate.in_flight(), 0);
  assert_eq!(wake_cnt.get(), 1);
  assert!(matches!(poll_with(fut.as_mut(), &waker), Poll::Ready(())));
  assert!(gate.try_drained().is_ok());

  // Reopen and reuse across 100 rounds.
  for _ in 0..100 {
    gate.cancel_drain();
    let g = gate.enter().expect("reopened gate must accept work");
    let mut f = pin!(gate.drained());
    assert!(poll_with(f.as_mut(), &waker).is_pending());
    drop(g);
    assert!(matches!(poll_with(f.as_mut(), &waker), Poll::Ready(())));
  }
  OK
}

#[test]
fn parse_listen_env_matches_pid_and_names() -> Void {
  let li = parse_listen_env(Some("42"), Some("2"), Some("http:metrics"), 42);
  assert_eq!(li.len(), 2);
  assert_eq!(li[0].fd, 3);
  assert_eq!(li[0].name.as_deref(), Some("http"));
  assert_eq!(li[1].fd, 4);
  assert_eq!(li[1].name.as_deref(), Some("metrics"));

  assert!(parse_listen_env(Some("99"), Some("2"), Some("a:b"), 42).is_empty());
  assert!(parse_listen_env(Some("42"), Some("0"), Some("a"), 42).is_empty());
  OK
}

#[test]
fn reexec_rejects_missing_binary() -> Void {
  let err = reexec(Path::new("/nonexistent/sd_reload_test_bin"), &[]).unwrap_err();
  assert!(matches!(err, Error::InvalidBinPath));
  OK
}

#[cfg(unix)]
#[test]
fn notify_delivers_datagrams_and_signal_handler_captures_sighup() -> Void {
  use std::os::unix::net::UnixDatagram;

  let dir = env::temp_dir().join(format!("sd-reload-test-{}", process::id()));
  let _ = fs::remove_dir_all(&dir);
  fs::create_dir_all(&dir)?;
  let sock_path = dir.join("notify.sock");
  let sock = UnixDatagram::bind(&sock_path)?;
  sock.set_read_timeout(Some(Duration::from_secs(2)))?;

  // SAFETY: single test process sets NOTIFY_SOCKET before calling notify helpers.
  unsafe { env::remove_var("NOTIFY_SOCKET") };
  assert!(!notify_ready()?);

  unsafe { env::set_var("NOTIFY_SOCKET", &sock_path) };
  assert!(notify_ready()?);
  assert!(notify_reloading()?);
  assert!(notify_stopping()?);
  assert!(notify_status("serving")?);
  unsafe { env::remove_var("NOTIFY_SOCKET") };

  let mut buf = [0_u8; 256];
  let n = sock.recv(&mut buf)?;
  assert_eq!(&buf[..n], b"READY=1");
  let n = sock.recv(&mut buf)?;
  let reloading = String::from_utf8_lossy(&buf[..n]);
  assert!(reloading.starts_with("RELOADING=1\nMONOTONIC_USEC="));
  let n = sock.recv(&mut buf)?;
  assert_eq!(&buf[..n], b"STOPPING=1");
  let n = sock.recv(&mut buf)?;
  assert_eq!(&buf[..n], b"STATUS=serving");

  let _ = fs::remove_dir_all(&dir);

  clear();
  install()?;
  unsafe {
    libc::raise(libc::SIGHUP);
  }
  assert_eq!(poll(), Some(Signal::Reload));
  assert_eq!(take(), Some(Signal::Reload));
  assert_eq!(poll(), None);
  OK
}

#[test]
fn warn_reload_cancels_drain_and_shuts_down() -> Void {
  let reload = WarnReload;
  reload.install_signals()?;
  assert!(!reload.notify_ready()?);
  assert!(!reload.notify_reloading()?);
  assert!(!reload.notify_stopping()?);
  assert!(!reload.notify_status("ok")?);
  assert!(!reload.notify_watchdog()?);
  assert!(reload.poll_signal().is_none());
  assert!(reload.take_signal().is_none());
  reload.clear_signal();
  assert!(reload.listen_fd_li().is_empty());

  let gate = DrainGate::new();
  let err = reload
    .reload_with_drain(&gate, Path::new("/nonexistent/bin"), &[], || Ok(()))
    .unwrap_err();
  assert!(matches!(err, Error::UnsupportedPlatform));
  assert!(!gate.is_draining());

  reload.shutdown_with_drain(&gate)?;
  assert!(gate.is_draining());

  let _default = platform();
  OK
}

#[test]
fn drain_gate_wait_draining_wakes_on_begin_drain_without_polling() -> Void {
  let gate = DrainGate::new();
  let guard = gate.enter().expect("open gate must accept work");

  let (waker, wake_cnt) = counting_waker();
  let mut fut = pin!(gate.wait_draining());
  assert!(poll_with(fut.as_mut(), &waker).is_pending());
  // Polling again with the same waker must not duplicate waker notifications.
  assert!(poll_with(fut.as_mut(), &waker).is_pending());
  assert_eq!(wake_cnt.get(), 0);

  // Entering draining wakes `wait_draining` immediately even while work is in flight.
  gate.begin_drain();
  assert_eq!(wake_cnt.get(), 1);
  assert!(matches!(poll_with(fut.as_mut(), &waker), Poll::Ready(())));
  assert_eq!(gate.in_flight(), 1);

  // Already-draining gate resolves immediately without registering a waker.
  let (waker2, wake_cnt2) = counting_waker();
  let mut already = pin!(gate.wait_draining());
  assert!(matches!(
    poll_with(already.as_mut(), &waker2),
    Poll::Ready(())
  ));
  assert_eq!(wake_cnt2.get(), 0);

  // Canceling drain returns `wait_draining` to pending until the next `begin_drain`.
  drop(guard);
  gate.cancel_drain();
  let mut reopened = pin!(gate.wait_draining());
  assert!(poll_with(reopened.as_mut(), &waker2).is_pending());
  gate.begin_drain();
  assert_eq!(wake_cnt2.get(), 1);
  assert!(matches!(
    poll_with(reopened.as_mut(), &waker2),
    Poll::Ready(())
  ));
  OK
}
