//! A broken workflow never fails the configuration:
//! it stays out of the set and the reason is logged.

#![warn(unreachable_pub)]

mod builtin;
mod env;
mod environment;
mod error;
mod manifest;
mod messages;
mod setting;
mod workflow;

#[cfg(test)]
mod setting_tests;

use builtin::messages as builtin_messages;

pub use builtin::descriptions as builtin_descriptions;
pub use env::{Host, parse_base_url};
pub use environment::{STELLATLAS_ENV_VARS, home_dir};
pub use manifest::{Hook, HookSet};
pub use manifest::{
    HookWhen, Manifest, Param, ParamType, is_integer, is_leaf_scalar, json_kind, pointer,
};
pub use messages::{
    ComfyMessages, FileMessages, Messages, ParamMessages, RecipeMessages, RunMessages,
    ToolMessages, builtin, fill,
};
pub use setting::{Descriptions, LogLevel, Paths, Setting, Timings};
pub use workflow::{Workflow, Workflows, report_broken};

#[derive(Debug)]
pub struct Config {
    pub setting: Setting,
    pub workflows: Workflows,
    pub config_file: std::path::PathBuf,
}

/// Every tool call reloads and reports broken workflows that were not present on the previous call.
pub fn load() -> Result<Config, String> {
    let config = load_unlogged()?;
    report_broken(&config.workflows);
    Ok(config)
}

/// Startup must initialize logging before the first warning can reach a sink,
/// so it loads silently and calls `report_broken` once the logger is ready.
pub fn load_unlogged() -> Result<Config, String> {
    let (config_file, setting) = setting::load()?;
    combine(setting, config_file)
}

fn combine(setting: Setting, config_file: std::path::PathBuf) -> Result<Config, String> {
    let env = env::load(&setting.paths.env_file)?;
    let workflows = workflow::load(&setting.paths.workflows_dir, &env.hosts);
    Ok(Config {
        setting,
        workflows,
        config_file,
    })
}

// Host names become directory names, workflow names come from file names:
// both must be a single path component,
// and enforcing it here keeps "look up by name" from ever becoming "build a path from a name".
fn validate_name(kind: &str, name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err(format!("{kind} name is empty"));
    }
    if name == "." || name == ".." {
        return Err(format!("{kind} name must not be \".\" or \"..\""));
    }
    if name.contains('/') {
        return Err(format!("{kind} name must not contain \"/\""));
    }
    if name.contains('\0') {
        return Err(format!("{kind} name must not contain NUL"));
    }
    if name.chars().any(|c| c.is_control()) {
        return Err(format!("{kind} name must not contain control characters"));
    }
    if name.trim() != name {
        return Err(format!(
            "{kind} name must not have leading or trailing whitespace"
        ));
    }
    if name.len() > 255 {
        return Err(format!("{kind} name exceeds 255 bytes"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::environment::Env;
    use std::fs;
    use std::path::{Path, PathBuf};
    use tempfile::TempDir;

    fn write_config(dir: &Path, text: &str) -> PathBuf {
        let path = dir.join("config.toml");
        fs::write(&path, text).unwrap();
        path
    }

    fn load_from(config_file: &Path, home: &Path) -> Result<Config, String> {
        combine(
            setting::load_with(config_file, home, &Env::empty())?,
            config_file.to_path_buf(),
        )
    }

    // Points the config at files inside the temp dir, so the real environment stays untouched.
    fn config_text(dir: &Path, env_file: &Path) -> String {
        format!(
            "[paths]\nenv_file = \"{}\"\nworkflows_dir = \"{}\"\n",
            env_file.display(),
            dir.join("workflows").display()
        )
    }

    #[test]
    fn env_is_read_from_the_path_the_config_declares() {
        let dir = TempDir::new().unwrap();
        let env_file = dir.path().join("custom.toml");
        fs::write(
            &env_file,
            "[[hosts]]\nname = \"local\"\ndescription = \"d\"\nbase_url = \"http://from-the-config:1234\"\n",
        )
        .unwrap();
        let config_file = write_config(dir.path(), &config_text(dir.path(), &env_file));

        let loaded = load_from(&config_file, dir.path()).unwrap();

        assert_eq!(
            loaded.workflows.hosts()[0].base_url,
            "http://from-the-config:1234/"
        );
    }

    #[test]
    fn a_broken_config_is_reported_before_the_env_is_read() {
        let dir = TempDir::new().unwrap();
        let config_file = write_config(dir.path(), "log_level = \n");

        let error = load_from(&config_file, dir.path()).unwrap_err();

        assert!(error.contains("config.toml"), "{error}");
        assert!(!error.contains(".env"), "{error}");
    }
}
