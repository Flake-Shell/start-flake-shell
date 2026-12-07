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

#[macro_use]
extern crate starlark;

mod backend;
mod shared;

/// Main entry that loads startup config.
fn main() {
    match backend::config_reader::load_startup_configs() {
        Ok(apps) => {
            for cur_app in &apps {
                println!(
                    "Launch config hit -> app: {} | args: {:?} | watch: {} | timeout: {}s | attempt: {}",
                    cur_app.name, cur_app.args, cur_app.watch, cur_app.timeout, cur_app.attempt
                );
            }
        }
        Err(e) => {
            eprintln!("Failed to load startup config: {e:#}");
        }
    }
}
