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

//! Path definition used by the application.

use std::path::PathBuf;

/// The system-wide startup config path.
#[cfg(target_os = "freebsd")]
pub const SYSTEM_CONFIG_PATH: &str = "/usr/local/share/flake-shell/startup_conf.star";

/// The system-wide startup config path.
#[cfg(not(target_os = "freebsd"))]
pub const SYSTEM_CONFIG_PATH: &str = "/usr/share/flake-shell/startup_conf.star";

/// The user-defined config path, needed to be appended after absolute path of $HOME.
const USER_CONFIG_SUFFIX: &str = ".local/share/flake-shell/startup_conf.star";

/// Gets the absolute path of system config path.
pub fn get_system_config_path() -> PathBuf {
    PathBuf::from(SYSTEM_CONFIG_PATH)
}

/// Gets the absolute path of user-defined config path, or None if not set.
pub fn user_config_path() -> Option<PathBuf> {
    let home = std::env::var("HOME").ok()?;
    Some(PathBuf::from(home).join(USER_CONFIG_SUFFIX))
}
