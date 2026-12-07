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

//! Application launcher

use std::os::unix::process::CommandExt;
use std::process::{Child, Command};

use anyhow::{Context, Result};

use super::config_reader::AppDef;

/// Launch an application defined in the startup configuration as `AppDef`.
///
/// The application leads a process group of its own, so that it and the processes it starts can
/// be signalled together, and does not get the signals of the terminal start-flake-shell runs in.
///
/// # Errors
///
/// Returns an error if the ELF binary cannot be found or the process fails to spawn.
pub fn launch(app: &AppDef) -> Result<Child> {
    Command::new(&app.name)
        .args(&app.args)
        .process_group(0)
        .spawn()
        .with_context(|| format!("failed to spawn `{}`", app.name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_launch_nonexistent_binary() {
        let app = AppDef {
            name: "this_binary_does_not_exist_xyz123".to_owned(),
            args: vec![],
            watch: false,
            timeout: 3,
            attempt: -1,
        };
        assert!(launch(&app).is_err());
    }

    #[test]
    fn test_launch_true_with_args() -> anyhow::Result<()> {
        let app = AppDef {
            name: "true".to_owned(),
            args: vec![],
            watch: false,
            timeout: 3,
            attempt: -1,
        };
        let mut child = launch(&app)?;
        let status = child.wait()?;
        anyhow::ensure!(status.success(), "`true` exited with {status}");
        Ok(())
    }

    #[test]
    fn test_launch_echo_with_args() -> anyhow::Result<()> {
        let app = AppDef {
            name: "echo".to_owned(),
            args: vec!["hello".to_owned(), "world".to_owned()],
            watch: false,
            timeout: 3,
            attempt: -1,
        };
        let mut child = launch(&app)?;
        let status = child.wait()?;
        anyhow::ensure!(status.success(), "`echo` exited with {status}");
        Ok(())
    }
}
