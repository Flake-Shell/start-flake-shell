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

//! The main entry point of start-flake-shell.

use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

#[macro_use]
extern crate starlark;

mod backend;
mod shared;

use backend::supervisor::Supervisor;
use backend::{logout, session};

/// How long applications get to exit after `SIGTERM` before they are killed.
const SHUTDOWN_GRACE: Duration = Duration::from_secs(5);

const USAGE: &str = "\
Usage: start-flake-shell [--exit-with-pid PID] [--session-manager]
       start-flake-shell --quit

Launch the applications of the startup configuration and watch them.

  --exit-with-pid PID  Shut down once process PID (the compositor) exits.
  --session-manager    Shut down when a panel asks to log out over D-Bus. Only for sessions
                       that end once start-flake-shell exits.
  --quit               Shut down the running start-flake-shell, which ends the session.
  -h, --help           Show this help.

On SIGTERM, SIGINT or SIGHUP, every application gets SIGTERM, then SIGKILL if it is still
running 5 seconds later.";

/// What the command line asks for.
#[derive(Debug, PartialEq, Eq)]
enum Command {
    /// Launch and watch the applications.
    Run {
        /// Shut down once this process exits.
        exit_with_pid: Option<i32>,
        /// Take logout requests over D-Bus.
        session_manager: bool,
    },
    /// Shut down the running instance.
    Quit,
    /// Show the usage.
    Help,
}

/// Parses the command line arguments, without the program name.
fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Command, String> {
    let mut args = args.into_iter();
    let mut exit_with_pid = None;
    let mut session_manager = false;
    let mut quit = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => return Ok(Command::Help),
            "--quit" => quit = true,
            "--session-manager" => session_manager = true,
            "--exit-with-pid" => {
                let value = args.next().ok_or("--exit-with-pid needs a process ID")?;
                let pid = value
                    .parse()
                    .ok()
                    .filter(|&pid: &i32| pid > 0)
                    .ok_or_else(|| format!("invalid process ID: {value}"))?;
                exit_with_pid = Some(pid);
            }
            _ => return Err(format!("unknown argument: {arg}")),
        }
    }
    if !quit {
        return Ok(Command::Run {
            exit_with_pid,
            session_manager,
        });
    }
    if exit_with_pid.is_some() || session_manager {
        return Err("--quit takes no other option".to_owned());
    }
    Ok(Command::Quit)
}

/// Loads the startup configuration, then launches and watches every application until they are
/// all done or a shutdown is requested.
fn run(exit_with_pid: Option<i32>, session_manager: bool) -> ExitCode {
    let apps = match backend::config_reader::load_startup_configs() {
        Ok(apps) => apps,
        Err(e) => {
            eprintln!("Failed to load startup config: {e:#}");
            return ExitCode::FAILURE;
        }
    };

    let supervisor = Arc::new(Supervisor::new());
    if let Err(e) = session::stop_on_signals(&supervisor) {
        eprintln!("{e:#}");
        return ExitCode::FAILURE;
    }
    if let Some(pid) = exit_with_pid {
        session::stop_when_gone(&supervisor, pid);
    }
    let _pid_file = session::PidFile::create()
        .inspect_err(|e| eprintln!("`start-flake-shell --quit` will not work: {e:#}"))
        .ok();
    // Before launching anything, so that the panels find it. Without it, they fall back to logind.
    let _logout = session_manager
        .then(|| logout::serve(&supervisor))
        .and_then(|served| {
            served
                .inspect_err(|e| eprintln!("Logout requests over D-Bus will not work: {e:#}"))
                .ok()
        });

    supervisor.run(apps, SHUTDOWN_GRACE);
    ExitCode::SUCCESS
}

/// Main entry: dispatches on the command line.
fn main() -> ExitCode {
    match parse_args(std::env::args().skip(1)) {
        Ok(Command::Run {
            exit_with_pid,
            session_manager,
        }) => run(exit_with_pid, session_manager),
        Ok(Command::Quit) => match session::quit() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("{e:#}");
                ExitCode::FAILURE
            }
        },
        Ok(Command::Help) => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("start-flake-shell: {e}\n\n{USAGE}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Command, String> {
        parse_args(args.iter().map(|&a| a.to_owned()))
    }

    #[test]
    fn test_parse_args() {
        assert_eq!(
            parse(&[]),
            Ok(Command::Run {
                exit_with_pid: None,
                session_manager: false,
            })
        );
        assert_eq!(
            parse(&["--exit-with-pid", "42"]),
            Ok(Command::Run {
                exit_with_pid: Some(42),
                session_manager: false,
            })
        );
        assert_eq!(
            parse(&["--exit-with-pid", "42", "--session-manager"]),
            Ok(Command::Run {
                exit_with_pid: Some(42),
                session_manager: true,
            })
        );
        assert_eq!(parse(&["--quit"]), Ok(Command::Quit));
        assert_eq!(parse(&["--help"]), Ok(Command::Help));
        assert!(parse(&["--exit-with-pid"]).is_err());
        assert!(parse(&["--exit-with-pid", "0"]).is_err());
        assert!(parse(&["--exit-with-pid", "x"]).is_err());
        assert!(parse(&["--quit", "--exit-with-pid", "42"]).is_err());
        assert!(parse(&["--quit", "--session-manager"]).is_err());
        assert!(parse(&["--bogus"]).is_err());
    }
}
