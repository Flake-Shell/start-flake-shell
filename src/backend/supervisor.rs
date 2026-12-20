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

//! Supervision of the launched applications and their orderly shutdown.
//!
//! Every application runs in a process group of its own, so that shutting it down also reaches
//! the processes it started. Shutdown sends `SIGTERM` to every group, waits for a grace period and
//! then sends `SIGKILL` to the groups still running.

use std::collections::HashSet;
use std::process::{Child, ExitStatus};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use nix::sys::signal::{Signal, killpg};
use nix::unistd::Pid;

use super::config_reader::AppDef;
use super::{launch_app, watch_app};

/// Tracks the running applications and stops them on shutdown.
#[derive(Debug, Default)]
pub struct Supervisor {
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Debug, Default)]
struct State {
    /// Set once shutdown begins; nothing is launched or restarted after that.
    stopping: bool,
    /// Process IDs of the running applications, each also the ID of its process group.
    running: HashSet<u32>,
    /// Number of watcher threads that have not finished yet.
    watchers: usize,
}

/// Marks a watcher thread as finished when dropped, even if the thread panics.
struct WatcherGuard(Arc<Supervisor>);

impl Drop for WatcherGuard {
    fn drop(&mut self) {
        self.0.lock().watchers -= 1;
        self.0.changed.notify_all();
    }
}

impl Supervisor {
    /// Creates a supervisor with nothing running.
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits until `done` holds, or until `timeout` passes. Returns whether `done` holds.
    fn wait_for(&self, done: impl Fn(&State) -> bool, timeout: Option<Duration>) -> bool {
        let deadline = timeout.map(|t| Instant::now() + t);
        let mut state = self.lock();
        while !done(&state) {
            state = match deadline {
                None => self
                    .changed
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner),
                Some(deadline) => {
                    let now = Instant::now();
                    if now >= deadline {
                        return false;
                    }
                    self.changed
                        .wait_timeout(state, deadline - now)
                        .unwrap_or_else(PoisonError::into_inner)
                        .0
                }
            };
        }
        drop(state);
        true
    }

    /// Launches `app`, unless shutdown has begun, in which case returns `None`.
    ///
    /// # Errors
    ///
    /// Returns an error if the process fails to spawn.
    pub fn launch(&self, app: &AppDef) -> Result<Option<Child>> {
        // Hold the lock while spawning, so that a concurrent stop() either sees the new
        // process or prevents it from starting.
        let mut state = self.lock();
        if state.stopping {
            return Ok(None);
        }
        let child = launch_app::launch(app)?;
        state.running.insert(child.id());
        drop(state);
        Ok(Some(child))
    }

    /// Waits for `child` to exit and stops tracking it.
    ///
    /// # Errors
    ///
    /// Returns an error if waiting for the process fails.
    pub fn wait(&self, mut child: Child) -> Result<ExitStatus> {
        let status = child.wait();
        self.lock().running.remove(&child.id());
        status.context("failed to wait for child")
    }

    /// Whether shutdown has begun.
    pub fn is_stopping(&self) -> bool {
        self.lock().stopping
    }

    /// Sleeps for `duration`, waking early if shutdown begins. Returns whether it has.
    pub fn sleep(&self, duration: Duration) -> bool {
        self.wait_for(|s| s.stopping, Some(duration)) || self.is_stopping()
    }

    /// Begins shutdown: stops launching and restarting, and sends `SIGTERM` to every application.
    pub fn stop(&self) {
        let mut state = self.lock();
        if !state.stopping {
            state.stopping = true;
            signal_all(&state.running, Signal::SIGTERM);
        }
        drop(state);
        self.changed.notify_all();
    }

    /// Sends `SIGKILL` to every application still running.
    pub fn kill_all(&self) {
        signal_all(&self.lock().running, Signal::SIGKILL);
    }

    /// Launches the applications one by one, watches each in a thread of its own, and returns once
    /// all of them are done.
    ///
    /// An application is launched only after the process of the one before it has been created, so
    /// the groups of the configuration start strictly one after another. One that fails to start
    /// is reported and does not hold back the rest.
    ///
    /// After shutdown begins, applications get `grace` to exit before they are killed.
    pub fn run(self: &Arc<Self>, apps: Vec<AppDef>, grace: Duration) {
        for app in apps {
            println!(
                "Launching -> {} | args: {:?} | watch: {} | timeout: {}s | attempt: {}",
                app.name, app.args, app.watch, app.timeout, app.attempt
            );
            let child = match self.launch(&app) {
                Ok(Some(child)) => child,
                // Shutdown has begun.
                Ok(None) => break,
                Err(e) => {
                    eprintln!("`{}`: {e:#}", app.name);
                    continue;
                }
            };
            self.lock().watchers += 1;
            let guard = WatcherGuard(Arc::clone(self));
            thread::spawn(move || {
                if let Err(e) = watch_app::watch(&app, child, &guard.0) {
                    eprintln!("`{}`: {e:#}", app.name);
                }
                drop(guard);
            });
        }

        self.wait_for(|s| s.watchers == 0 || s.stopping, None);
        if !self.wait_for(|s| s.watchers == 0, Some(grace)) {
            eprintln!(
                "Applications still running {}s after SIGTERM; sending SIGKILL",
                grace.as_secs()
            );
            self.kill_all();
            self.wait_for(|s| s.watchers == 0, None);
        }
    }
}

/// Sends `signal` to the process group of every application in `running`.
fn signal_all(running: &HashSet<u32>, signal: Signal) {
    for &pid in running {
        if let Ok(pgid) = i32::try_from(pid) {
            // The group may be gone already; there is nothing to do about other errors.
            let _ = killpg(Pid::from_raw(pgid), signal);
        }
    }
}

#[cfg(test)]
#[allow(clippy::panic_in_result_fn)]
mod tests {
    use super::*;

    fn app(name: &str, args: &[&str], watch: bool) -> AppDef {
        AppDef {
            name: name.to_owned(),
            args: args.iter().map(|&a| a.to_owned()).collect(),
            watch,
            timeout: 0,
            attempt: -1,
        }
    }

    #[test]
    fn test_run_returns_when_unwatched_apps_exit() {
        let sup = Arc::new(Supervisor::new());
        sup.run(vec![app("true", &[], false)], Duration::from_secs(5));
        assert!(!sup.is_stopping());
    }

    #[test]
    fn test_run_continues_after_an_app_fails_to_start() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let marker = dir.path().join("started");
        let marker_arg = marker.to_str().context("temp path is not UTF-8")?;
        let sup = Arc::new(Supervisor::new());
        sup.run(
            vec![
                app("this_binary_does_not_exist_xyz123", &[], true),
                app("touch", &[marker_arg], false),
            ],
            Duration::from_secs(5),
        );
        assert!(marker.exists());
        Ok(())
    }

    /// Start times follow the list order, and applications that keep running do not block later
    /// ones.
    #[test]
    #[cfg(target_os = "linux")] // Uses the Linux procfs start time.
    fn test_run_launches_in_order() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().to_str().context("temp path is not UTF-8")?;
        let names = ["a", "b", "c", "d"];
        let apps = names
            .iter()
            .map(|n| {
                let script = format!("cut -d' ' -f22 /proc/$$/stat > {path}/{n}; exec sleep 30");
                app("sh", &["-c", &script], false)
            })
            .collect();
        let sup = Arc::new(Supervisor::new());
        let runner = Arc::clone(&sup);
        let thread = thread::spawn(move || runner.run(apps, Duration::from_secs(5)));
        let start = Instant::now();
        let read = |n: &&str| -> Option<u64> {
            let content = std::fs::read_to_string(dir.path().join(n)).ok()?;
            content.trim().parse().ok()
        };
        let mut started: Vec<u64> = Vec::new();
        while started.len() < names.len() && start.elapsed() < Duration::from_secs(10) {
            thread::sleep(Duration::from_millis(20));
            started = names.iter().filter_map(read).collect();
        }
        sup.stop();
        assert!(thread.join().is_ok());
        assert_eq!(started.len(), names.len());
        assert!(started.is_sorted());
        Ok(())
    }

    #[test]
    fn test_stop_terminates_running_apps() {
        let sup = Arc::new(Supervisor::new());
        let stopper = Arc::clone(&sup);
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(300));
            stopper.stop();
        });
        let start = Instant::now();
        // Watched, so without a stop this would restart forever.
        sup.run(vec![app("sleep", &["30"], true)], Duration::from_secs(5));
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn test_stop_kills_apps_that_ignore_sigterm() {
        let sup = Arc::new(Supervisor::new());
        let stopper = Arc::clone(&sup);
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(300));
            stopper.stop();
        });
        let start = Instant::now();
        // An ignored signal stays ignored across exec, so `sleep` ignores SIGTERM too.
        sup.run(
            vec![app("sh", &["-c", "trap '' TERM; sleep 30"], false)],
            Duration::from_secs(1),
        );
        let elapsed = start.elapsed();
        assert!(elapsed >= Duration::from_secs(1));
        assert!(elapsed < Duration::from_secs(10));
    }

    #[test]
    fn test_nothing_launches_after_stop() -> Result<()> {
        let sup = Supervisor::new();
        sup.stop();
        assert!(sup.launch(&app("true", &[], false))?.is_none());
        Ok(())
    }

    #[test]
    fn test_stop_interrupts_sleep() {
        let sup = Arc::new(Supervisor::new());
        let stopper = Arc::clone(&sup);
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(100));
            stopper.stop();
        });
        let start = Instant::now();
        assert!(sup.sleep(Duration::from_secs(30)));
        assert!(start.elapsed() < Duration::from_secs(5));
    }
}
