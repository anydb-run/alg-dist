//! In-place executable replacement preserving PID for systemd `ExecReload`.

use std::{ffi::OsString, path::Path};

use crate::error::{Error, Result};

/// Replaces the current process image with `bin_path` and `arg_li`.
///
/// On Unix this calls `execve`, preserving `$MAINPID` so systemd continues
/// tracking the reloaded daemon without spawning a new supervisor tree.
/// Returns an error only when validation or `execve` fails.
pub fn reexec(bin_path: &Path, arg_li: &[OsString]) -> Result<()> {
  if bin_path.as_os_str().is_empty() || !bin_path.is_file() {
    return Err(Error::InvalidBinPath);
  }
  exec_platform(bin_path, arg_li)
}

#[cfg(unix)]
fn exec_platform(bin_path: &Path, arg_li: &[OsString]) -> Result<()> {
  use std::{os::unix::process::CommandExt, process::Command};

  let err = Command::new(bin_path).args(arg_li).exec();
  Err(Error::Io(err))
}

#[cfg(not(unix))]
fn exec_platform(_bin_path: &Path, _arg_li: &[OsString]) -> Result<()> {
  Err(Error::UnsupportedPlatform)
}
