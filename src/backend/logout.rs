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

//! Takes the logout requests that panels send to the session manager over D-Bus.
//!
//! flake-top-panel and Husky-Panel look for the session manager of a known desktop on the session
//! bus and call its `Logout` method. If there is none, they have logind terminate the session, which
//! kills everything in it at once. Here start-flake-shell takes the place of MATE's session
//! manager: both panels know it, and unlike the names of GNOME and Xfce, toolkits do not expect
//! more of it, such as registering clients.

use std::sync::Arc;

use anyhow::{Context, Result};
use zbus::blocking::Connection;
use zbus::blocking::connection::Builder;

use super::supervisor::Supervisor;

/// The bus name that the panels look for.
const BUS_NAME: &str = "org.mate.SessionManager";

/// The object that the panels call.
const OBJECT_PATH: &str = "/org/mate/SessionManager";

/// The D-Bus object that receives the requests.
struct SessionManager(Arc<Supervisor>);

#[zbus::interface(name = "org.mate.SessionManager")]
impl SessionManager {
    /// Ends the session. `mode` says whether to ask the user first (0), not to ask (1) or to
    /// force it (2); there is no dialog here, so all of them do the same.
    fn logout(&self, mode: u32) {
        eprintln!("Received a logout request over D-Bus (mode {mode}); shutting down");
        self.0.stop();
    }
}

/// Serves logout requests on the session bus, shutting `supervisor` down on the first one, until
/// the returned connection is dropped.
///
/// # Errors
///
/// Returns an error if the session bus is unreachable or another program has the name.
pub fn serve(supervisor: &Arc<Supervisor>) -> Result<Connection> {
    Builder::session()
        .and_then(|b| b.serve_at(OBJECT_PATH, SessionManager(Arc::clone(supervisor))))
        .and_then(|b| b.name(BUS_NAME))
        // By default, another instance could take the name over and leave this one without it.
        .map(|b| {
            b.allow_name_replacements(false)
                .replace_existing_names(false)
        })
        .and_then(Builder::build)
        .with_context(|| format!("serving {BUS_NAME} on the session bus"))
}

#[cfg(test)]
#[allow(clippy::panic_in_result_fn)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixStream;
    use std::thread;

    /// Makes the call of the panels over a direct connection, which needs no message bus.
    #[test]
    fn test_logout_call_stops_the_supervisor() -> Result<()> {
        let supervisor = Arc::new(Supervisor::new());
        let (server_end, client_end) = UnixStream::pair()?;
        let client = thread::spawn(move || -> zbus::Result<()> {
            let client = Builder::async_io_unix_stream(client_end).p2p().build()?;
            client.call_method(
                None::<&str>,
                OBJECT_PATH,
                Some("org.mate.SessionManager"),
                "Logout",
                &1u32,
            )?;
            Ok(())
        });
        let _server = Builder::async_io_unix_stream(server_end)
            .server(zbus::Guid::generate())?
            .p2p()
            .serve_at(OBJECT_PATH, SessionManager(Arc::clone(&supervisor)))?
            .build()?;
        client
            .join()
            .map_err(|_| anyhow::anyhow!("the client panicked"))??;
        assert!(supervisor.is_stopping());
        Ok(())
    }
}
