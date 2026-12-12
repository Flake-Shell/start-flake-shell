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

//! Reads Starlark-based startup configuration files.

#![allow(unsafe_code)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;

use anyhow::{Context, Result, bail};
use starlark::any::ProvidesStaticType;
use starlark::environment::{GlobalsBuilder, Module};
use starlark::eval::Evaluator;
use starlark::syntax::{AstModule, Dialect};
use starlark::values::list::UnpackList;
use starlark::values::none::NoneType;

use crate::shared::app_paths::{SYSTEM_CONFIG_PATH, user_config_path};

/// Default restart delay in seconds when `watch` is enabled.
const DEFAULT_TIMEOUT_SECS: i32 = 3;

/// Default attempt budget: -1 means unlimited retries.
const DEFAULT_ATTEMPT: i32 = -1;

/// Parse application startup entry defined from a starlark configuration file.
#[derive(Debug, Clone)]
pub struct AppDef {
    /// ELF binary name to launch.
    pub name: String,
    /// Arguments to pass to that ELF.
    pub args: Vec<String>,
    /// Whether the process should be watched (restarted on exit).
    pub watch: bool,
    /// Seconds to wait before restarting after an exit.
    ///
    /// Only effective when [`watch`](Self::watch) is `true`.
    /// Default: [`DEFAULT_TIMEOUT_SECS`].
    pub timeout: i32,
    /// Retry budget after a crash storm (3+ exits within 10 seconds).
    ///
    /// - Each restart consumes one attempt.
    /// - If the process runs stably for 10+ seconds, the budget resets.
    /// - `0` means no more restart attempts.
    /// - `-1` means unlimited retries.
    ///
    /// Default: [`DEFAULT_ATTEMPT`] (-1, unlimited).
    pub attempt: i32,
}

/// Internal collector that gathers `app()` calls during Starlark evaluation.
#[allow(unsafe_code)]
#[derive(Debug, Default, ProvidesStaticType)]
struct AppCollector {
    apps: RefCell<Vec<AppDef>>,
}

impl AppCollector {
    /// Put collected apps into a vec.
    fn into_apps(self) -> Vec<AppDef> {
        self.apps.into_inner()
    }
}

/// Starlark DSL is customized。
/// The full form is app(name, args = [], watch = False, timeout = 3, attempt = -1).
#[starlark_module]
fn startup_dsl(cur_builder: &mut GlobalsBuilder) {
    /// Declare an application to be launched at startup.
    ///
    /// # Arguments
    /// * `name`    - ELF binary name (required).
    /// * `args`    - list of command-line arguments (default: `[]`).
    /// * `watch`   - if `True`, restart on exit (default: `False`).
    /// * `timeout` - seconds to wait before restart, only when `watch=True` (default: `3`).
    /// * `attempt` - retry budget after crash storm, `-1` for unlimited (default: `-1`).
    fn app(
        name: String,
        #[starlark(default = UnpackList::default())] args: UnpackList<String>,
        #[starlark(default = false)] watch: bool,
        #[starlark(default = DEFAULT_TIMEOUT_SECS)] timeout: i32,
        #[starlark(default = DEFAULT_ATTEMPT)] attempt: i32,
        eval: &mut Evaluator,
    ) -> anyhow::Result<NoneType> {
        let collector = eval
            .extra
            .and_then(|e| e.downcast_ref::<AppCollector>())
            .context("internal: evaluator extra missing AppCollector")?;

        collector.apps.borrow_mut().push(AppDef {
            name,
            args: args.items.into_iter().collect(),
            watch,
            timeout,
            attempt,
        });

        Ok(NoneType)
    }
}

/// Evaluate a single `.star` file and return the list of `AppDef`s it declares.
fn load_star_file(path: &Path) -> Result<Vec<AppDef>> {
    let content =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;

    let ast = AstModule::parse(&path.display().to_string(), content, &Dialect::Standard)
        .map_err(|e| anyhow::anyhow!("parsing {}: {e}", path.display()))?;

    let globals = GlobalsBuilder::standard().with(startup_dsl).build();
    let collector = AppCollector::default();

    Module::with_temp_heap(|module| {
        let mut eval = Evaluator::new(&module);
        eval.extra = Some(&collector);
        eval.eval_module(ast, &globals)
            .map_err(|e| anyhow::anyhow!("evaluating {}: {e}", path.display()))?;
        Ok::<_, anyhow::Error>(())
    })?;

    Ok(collector.into_apps())
}

/// Load startup configuration by merging system and user-local .star files.
pub fn load_startup_configs() -> Result<Vec<AppDef>> {
    let system_path = crate::shared::app_paths::get_system_config_path();
    let user_path = user_config_path();

    let mut merged: HashMap<String, AppDef> = HashMap::new();
    let mut order: Vec<String> = Vec::new();

    if system_path.exists() {
        let apps = load_star_file(&system_path)?;
        for app in apps {
            order.push(app.name.clone());
            merged.insert(app.name.clone(), app);
        }
    }

    // A mistake in the user's configuration must not leave the session without a shell: report
    // it and carry on with the system-wide configuration alone.
    let user_apps = match user_path {
        Some(ref user) if user.exists() => load_star_file(user).unwrap_or_else(|e| {
            eprintln!("Ignoring the user configuration: {e:#}");
            Vec::new()
        }),
        _ => Vec::new(),
    };
    for app in user_apps {
        if !merged.contains_key(&app.name) {
            order.push(app.name.clone());
        }
        merged.insert(app.name.clone(), app);
    }

    if merged.is_empty() {
        bail!("No startup configuration found at {SYSTEM_CONFIG_PATH} or {user_path:?}");
    }

    Ok(order
        .into_iter()
        .filter_map(|k| merged.remove(&k))
        .collect())
}

#[cfg(test)]
#[allow(clippy::panic_in_result_fn)]
mod tests {
    use super::*;
    use std::io::Write;

    /// Write a `.star` file to a temp directory and parse it.
    fn parse_star(content: &str) -> anyhow::Result<Vec<AppDef>> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("test.star");
        {
            let mut f = std::fs::File::create(&path)?;
            f.write_all(content.as_bytes())?;
        }
        load_star_file(&path)
    }

    #[test]
    fn test_single_app_defaults() -> anyhow::Result<()> {
        let apps = parse_star(r#"app("firefox")"#)?;
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].name, "firefox");
        assert_eq!(apps[0].args, Vec::<String>::new());
        assert!(!apps[0].watch);
        assert_eq!(apps[0].timeout, DEFAULT_TIMEOUT_SECS);
        assert_eq!(apps[0].attempt, DEFAULT_ATTEMPT);
        Ok(())
    }

    #[test]
    fn test_app_with_args_and_watch() -> anyhow::Result<()> {
        let apps = parse_star(r#"app("kitty", args = ["--title", "main"], watch = True)"#)?;
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].name, "kitty");
        assert_eq!(apps[0].args, vec!["--title", "main"]);
        assert!(apps[0].watch);
        assert_eq!(apps[0].timeout, DEFAULT_TIMEOUT_SECS);
        assert_eq!(apps[0].attempt, DEFAULT_ATTEMPT);
        Ok(())
    }

    #[test]
    fn test_app_with_timeout_and_attempt() -> anyhow::Result<()> {
        let apps = parse_star(r#"app("server", watch = True, timeout = 10, attempt = 5)"#)?;
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].name, "server");
        assert!(apps[0].watch);
        assert_eq!(apps[0].timeout, 10);
        assert_eq!(apps[0].attempt, 5);
        Ok(())
    }

    #[test]
    fn test_app_with_unlimited_attempt() -> anyhow::Result<()> {
        let apps = parse_star(r#"app("daemon", watch = True, timeout = 5, attempt = -1)"#)?;
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].timeout, 5);
        assert_eq!(apps[0].attempt, -1);
        Ok(())
    }

    #[test]
    fn test_multiple_apps() -> anyhow::Result<()> {
        let apps = parse_star(
            r#"
app("firefox")
app("kitty", args = ["--title", "main"])
app("discord", watch = True)
"#,
        )?;
        assert_eq!(apps.len(), 3);
        assert_eq!(apps[0].name, "firefox");
        assert_eq!(apps[1].name, "kitty");
        assert_eq!(apps[1].args, vec!["--title", "main"]);
        assert_eq!(apps[2].name, "discord");
        assert!(apps[2].watch);
        Ok(())
    }

    /// The default configuration that the packages install must stay valid.
    #[test]
    fn test_default_config() -> anyhow::Result<()> {
        let apps = parse_star(include_str!("../../data/startup_config.star"))?;
        let names: Vec<&str> = apps.iter().map(|a| a.name.as_str()).collect();
        // The panel needs the SNI server, so its group comes later. Which panel it is may change.
        assert_eq!(names.len(), 2);
        assert_eq!(names[0], "flake-sni-server");
        for app in &apps {
            assert_eq!(app.args, Vec::<String>::new());
            assert!(app.watch);
            assert_eq!(app.timeout, DEFAULT_TIMEOUT_SECS);
            assert_eq!(app.attempt, -1);
        }
        Ok(())
    }

    /// The default configuration's helpers pass every field of an entry to `app()`.
    #[test]
    fn test_default_config_passes_every_field() -> anyhow::Result<()> {
        let default = include_str!("../../data/startup_config.star");
        let call = "launch(GROUPS, ENABLED)";
        assert_eq!(default.matches(call).count(), 1);
        let apps = parse_star(&default.replace(
            call,
            r#"launch({"g": [{"name": "x", "args": ["-a"], "watch": True, "timeout": 10, "attempt": 3}]}, ["g"])"#,
        ))?;
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].name, "x");
        assert_eq!(apps[0].args, vec!["-a"]);
        assert!(apps[0].watch);
        assert_eq!(apps[0].timeout, 10);
        assert_eq!(apps[0].attempt, 3);
        Ok(())
    }

    /// The advanced example that the packages install must stay valid.
    #[test]
    fn test_advanced_example() -> anyhow::Result<()> {
        let apps = parse_star(include_str!("../../examples/advanced_startup_config.star"))?;
        let names: Vec<&str> = apps.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(
            names,
            ["waybar", "swayidle", "swaylock", "kitty", "firefox"]
        );
        assert_eq!(apps[1].args, vec!["-w", "-t", "300"]);
        assert!(apps[2].watch);
        assert_eq!(apps[2].args, vec!["-f", "--clock"]);
        assert_eq!(apps[2].timeout, DEFAULT_TIMEOUT_SECS);
        assert_eq!(apps[2].attempt, DEFAULT_ATTEMPT);
        Ok(())
    }
}
