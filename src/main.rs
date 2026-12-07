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

use std::thread;

#[macro_use]
extern crate starlark;

mod backend;
mod shared;

/// Main entry that loads startup config, launches each app, and watches them.
fn main() {
    let apps = match backend::config_reader::load_startup_configs() {
        Ok(apps) => apps,
        Err(e) => {
            eprintln!("Failed to load startup config: {e:#}");
            return;
        }
    };

    let mut handles = Vec::with_capacity(apps.len());

    for app in apps {
        println!(
            "Launching -> {} | args: {:?} | watch: {} | timeout: {}s | attempt: {}",
            app.name, app.args, app.watch, app.timeout, app.attempt
        );

        let child = match backend::launch_app::launch(&app) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("Failed to launch `{}`: {e:#}", app.name);
                continue;
            }
        };

        let handle = thread::spawn(move || {
            if let Err(e) = backend::watch_app::watch(&app, child) {
                eprintln!("Watch error for `{}`: {e:#}", app.name);
            }
        });
        handles.push(handle);
    }

    for handle in handles {
        let _ = handle.join();
    }
}
