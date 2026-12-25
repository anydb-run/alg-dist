//! systemd socket activation (`LISTEN_PID`, `LISTEN_FDS`, `LISTEN_FDNAMES`) helpers.

use std::{env, process};

const FIRST_LISTEN_FD: i32 = 3;
const MAX_LISTEN_FDS: i32 = 1024;

/// One pre-opened socket descriptor passed across exec by systemd.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListenFd {
  /// Raw Unix file descriptor number (starting at `3`).
  pub fd: i32,
  /// Optional logical name from `LISTEN_FDNAMES`.
  pub name: Option<String>,
}

/// Reads and validates systemd-inherited listening descriptors for the current process.
pub fn listen_fd_li() -> Vec<ListenFd> {
  let pid_raw = env::var("LISTEN_PID").ok();
  let fds_raw = env::var("LISTEN_FDS").ok();
  let names_raw = env::var("LISTEN_FDNAMES").ok();
  parse_listen_env(
    pid_raw.as_deref(),
    fds_raw.as_deref(),
    names_raw.as_deref(),
    process::id(),
  )
}

/// Pure parser for `LISTEN_PID`, `LISTEN_FDS`, and `LISTEN_FDNAMES`.
///
/// Rejects non-positive counts, values above `MAX_LISTEN_FDS` (`1024`), and counts
/// whose descriptor numbers would overflow `i32` by returning an empty list.
pub fn parse_listen_env(
  pid_raw: Option<&str>,
  fds_raw: Option<&str>,
  names_raw: Option<&str>,
  current_pid: u32,
) -> Vec<ListenFd> {
  let Some(pid) = pid_raw.and_then(|s| s.parse::<u32>().ok()) else {
    return Vec::new();
  };
  if pid != current_pid {
    return Vec::new();
  }
  let Some(cnt) = fds_raw.and_then(|s| s.parse::<i32>().ok()) else {
    return Vec::new();
  };
  if cnt <= 0 || cnt > MAX_LISTEN_FDS || FIRST_LISTEN_FD.checked_add(cnt - 1).is_none() {
    return Vec::new();
  }
  let Ok(cap) = usize::try_from(cnt) else {
    return Vec::new();
  };

  let mut name_iter = names_raw.unwrap_or("").split(':');
  let mut out = Vec::with_capacity(cap);
  for offset in 0..cnt {
    let Some(fd) = FIRST_LISTEN_FD.checked_add(offset) else {
      return Vec::new();
    };
    let name = name_iter
      .next()
      .filter(|s| !s.is_empty())
      .map(str::to_owned);
    out.push(ListenFd { fd, name });
  }
  out
}
