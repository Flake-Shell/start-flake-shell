// Copyright (C) 2026 CharOfString <root@charofstring.cc>
//
//
// This software is free software: you can redistribute it and/or modify it under the terms of the
// GNU General Public License as published by the Free Software Foundation, either version 3 of the
// License, or (at your option) any later version.
//
// This software is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY;
// without even the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License along with this software. If
// not, see <https://www.gnu.org/licenses/>.

//! The ways a session ends: signals, the exit of the compositor, and `start-flake-shell --quit`.
//! Logout requests over D-Bus are in [`logout`](super::logout).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use nix::errno::Errno;
use nix::sys::signal::{Signal, kill};
use nix::unistd::Pid;
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use signal_hook::iterator::Signals;

use super::supervisor::Supervisor;

/// The name of this program, as the kernel records it: at most 15 bytes.
#[cfg(not(target_os = "freebsd"))]
const COMM: &str = "start-flake-she";

/// FreeBSD records the whole executable name (MAXCOMLEN is 19).
#[cfg(target_os = "freebsd")]
const COMM: &str = "start-flake-shell";

/// How often the process given to `--exit-with-pid` is checked.
const PID_POLL_INTERVAL: Duration = Duration::from_secs(1);

/// Where the running instance records its process ID: `$XDG_RUNTIME_DIR/start-flake-shell.pid`.
fn pid_file_path() -> Option<PathBuf> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")?;
    Some(Path::new(&dir).join("start-flake-shell.pid"))
}

/// The pid file of the running instance, removed when dropped.
#[derive(Debug)]
pub struct PidFile(PathBuf);

impl PidFile {
    /// Records the process ID of this instance, for `start-flake-shell --quit`.
    ///
    /// # Errors
    ///
    /// Returns an error if `XDG_RUNTIME_DIR` is unset or the file cannot be written.
    pub fn create() -> Result<Self> {
        let path = pid_file_path().context("XDG_RUNTIME_DIR is not set")?;
        std::fs::write(&path, format!("{}\n", std::process::id()))
            .with_context(|| format!("writing {}", path.display()))?;
        Ok(Self(path))
    }
}

impl Drop for PidFile {
    fn drop(&mut self) {
        // Leave the file alone if another instance has replaced it since.
        let ours = std::fs::read_to_string(&self.0)
            .is_ok_and(|s| s.trim() == std::process::id().to_string());
        if ours {
            let _ = std::fs::remove_file(&self.0);
        }
    }
}

/// Asks the running instance of this user to shut down, which ends the session.
///
/// # Errors
///
/// Returns an error if no instance is running or it cannot be signalled.
pub fn quit() -> Result<()> {
    let path = pid_file_path().context("XDG_RUNTIME_DIR is not set")?;
    let content = std::fs::read_to_string(&path).with_context(|| {
        format!(
            "no running start-flake-shell ({} unreadable)",
            path.display()
        )
    })?;
    let pid: i32 = content
        .trim()
        .parse()
        .ok()
        .filter(|&pid| pid > 0)
        .with_context(|| format!("invalid process ID in {}", path.display()))?;

    // A stale file may name a process ID that now belongs to another program.
    if !is_launcher(pid) {
        bail!("no running start-flake-shell (stale {})", path.display());
    }

    kill(Pid::from_raw(pid), Signal::SIGTERM)
        .with_context(|| format!("signalling start-flake-shell ({pid})"))
}

#[cfg(not(target_os = "freebsd"))]
fn is_launcher(pid: i32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/comm")).is_ok_and(|comm| comm.trim_end() == COMM)
}

#[cfg(target_os = "freebsd")]
fn is_launcher(pid: i32) -> bool {
    std::process::Command::new("/bin/ps")
        .args(["-o", "comm=", "-p", &pid.to_string()])
        .output()
        .is_ok_and(|output| {
            output.status.success() && String::from_utf8_lossy(&output.stdout).trim() == COMM
        })
}

/// Shuts `supervisor` down on `SIGTERM`, `SIGINT` or `SIGHUP`. A second signal kills the
/// applications at once instead of waiting for the grace period.
///
/// # Errors
///
/// Returns an error if the signal handlers cannot be installed.
pub fn stop_on_signals(supervisor: &Arc<Supervisor>) -> Result<()> {
    let mut signals =
        Signals::new([SIGTERM, SIGINT, SIGHUP]).context("installing signal handlers")?;
    let supervisor = Arc::clone(supervisor);
    thread::spawn(move || {
        for signal in signals.forever() {
            if supervisor.is_stopping() {
                eprintln!("Received signal {signal} again; killing all applications");
                supervisor.kill_all();
            } else {
                eprintln!("Received signal {signal}; shutting down");
                supervisor.stop();
            }
        }
    });
    Ok(())
}

/// Shuts `supervisor` down once the process `pid` (the compositor) has exited.
pub fn stop_when_gone(supervisor: &Arc<Supervisor>, pid: i32) {
    let supervisor = Arc::clone(supervisor);
    thread::spawn(move || {
        // Signal 0 only checks that the process exists; EPERM means it exists but is not ours.
        while kill(Pid::from_raw(pid), None::<Signal>) != Err(Errno::ESRCH) {
            thread::sleep(PID_POLL_INTERVAL);
        }
        eprintln!("Process {pid} has exited; shutting down");
        supervisor.stop();
    });
}

#[cfg(test)]
#[allow(clippy::panic_in_result_fn)]
mod tests {
    use super::*;
    use std::process::Command;
    use std::time::Instant;

    #[test]
    #[cfg(not(target_os = "freebsd"))]
    fn test_comm_is_the_truncated_program_name() {
        assert!("start-flake-shell".starts_with(COMM));
        assert_eq!(COMM.len(), 15);
    }

    #[test]
    fn test_stop_when_gone() -> Result<()> {
        let supervisor = Arc::new(Supervisor::new());
        let mut child = Command::new("sleep").arg("0.2").spawn()?;
        let pid = i32::try_from(child.id())?;
        stop_when_gone(&supervisor, pid);
        assert!(!supervisor.is_stopping());
        // Reap it: a zombie still exists as far as kill() is concerned.
        child.wait()?;
        let start = Instant::now();
        assert!(supervisor.sleep(Duration::from_secs(10)));
        assert!(start.elapsed() < Duration::from_secs(5));
        Ok(())
    }
}
