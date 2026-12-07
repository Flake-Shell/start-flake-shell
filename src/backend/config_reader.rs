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

/// Parse application startup entry defined from a starlark configuration file.
#[derive(Debug, Clone)]
pub struct AppDef {
    /// ELF binary name to launch.
    pub name: String,
    /// Arguments to pass to that ELF.
    pub args: Vec<String>,
    /// Whether the process should be watched (restarted on exit).
    pub watch: bool,
}

/// Internal collector that gathers app() calls during Starlark evaluation.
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

/// Starlark DSL is customized, the full form is app(name, args = [], watch = False).
#[starlark_module]
fn startup_dsl(cur_builder: &mut GlobalsBuilder) {
    /// Declare an application to be launched at startup.
    fn app(
        name: String,
        #[starlark(default = UnpackList::default())] args: UnpackList<String>,
        #[starlark(default = false)] watch: bool,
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
        });

        Ok(NoneType)
    }
}

/// Evaluate a single .star file and return the list of AppDefs it declares.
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

    if let Some(ref user) = user_path
        && user.exists()
    {
        let apps = load_star_file(user)?;
        for app in apps {
            if !merged.contains_key(&app.name) {
                order.push(app.name.clone());
            }
            merged.insert(app.name.clone(), app);
        }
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
mod tests {
    use super::*;
    use std::io::Write;

    /// Write a `.star` file to a temp directory and parse it.
    fn parse_star(content: &str) -> Vec<AppDef> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.star");
        {
            let mut f = std::fs::File::create(&path).unwrap();
            f.write_all(content.as_bytes()).unwrap();
        }
        load_star_file(&path).unwrap()
    }

    #[test]
    fn test_single_app_defaults() {
        let apps = parse_star(r#"app("firefox")"#);
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].name, "firefox");
        assert!(apps[0].args.is_empty());
        assert!(!apps[0].watch);
    }

    #[test]
    fn test_app_with_args_and_watch() {
        let apps = parse_star(r#"app("kitty", args = ["--title", "main"], watch = True)"#);
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].name, "kitty");
        assert_eq!(apps[0].args, vec!["--title", "main"]);
        assert!(apps[0].watch);
    }

    #[test]
    fn test_multiple_apps() {
        let apps = parse_star(
            r#"
app("firefox")
app("kitty", args = ["--title", "main"])
app("discord", watch = True)
"#,
        );
        assert_eq!(apps.len(), 3);
        assert_eq!(apps[0].name, "firefox");
        assert_eq!(apps[1].name, "kitty");
        assert_eq!(apps[1].args, vec!["--title", "main"]);
        assert_eq!(apps[2].name, "discord");
        assert!(apps[2].watch);
    }
}
