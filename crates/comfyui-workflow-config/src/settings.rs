use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use toml::Value;

use super::builtin::CONFIG_TOML;
use super::messages::Messages;
use super::runtime_env::RuntimeEnv;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

impl LogLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Trace => "trace",
            Self::Debug => "debug",
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
        }
    }
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Paths {
    pub env_file: PathBuf,
    pub logs_dir: PathBuf,
    pub output_dir: PathBuf,
    pub workflows_dir: PathBuf,
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timings {
    pub timeout_seconds: u64,
    pub poll_interval_ms: u64,
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Descriptions {
    pub list_hosts_tool: String,
    pub list_workflows_tool: String,
    pub get_workflow_params_tool: String,
    pub run_tool: String,
    pub host_name_arg: String,
    pub workflow_name_arg: String,
    pub params_arg: String,
    pub output_path_arg: String,
    pub timeout_seconds_arg: String,
    pub recipe_file_arg: String,
    pub hint_hosts: String,
    pub hint_workflows: String,
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub log_level: LogLevel,
    pub paths: Paths,
    pub timings: Timings,
    pub descriptions: Descriptions,
    pub messages: Messages,
}

pub(super) struct LoadedSettings {
    pub(super) config_file: PathBuf,
    pub(super) settings: Settings,
}

pub(super) fn load_settings() -> Result<LoadedSettings, String> {
    let env = RuntimeEnv::process();
    let home = env
        .home_dir()
        .ok_or_else(|| "HOME is not set".to_string())?;
    load_with_runtime_env(&home, &env)
}

pub(super) fn load_with_runtime_env(
    home: &Path,
    env: &RuntimeEnv,
) -> Result<LoadedSettings, String> {
    let config_file = env.config_file(home);
    let settings = load_settings_from_file(&config_file, home, env)?;
    Ok(LoadedSettings {
        config_file,
        settings,
    })
}

pub(super) fn load_settings_from_file(
    config_file: &Path,
    home: &Path,
    env: &RuntimeEnv,
) -> Result<Settings, String> {
    let builtin = expand_paths(parse_toml(CONFIG_TOML, "sim/config.toml")?, home, home, env)?;
    build(builtin.clone(), "sim/config.toml")?;

    let user = match fs::read_to_string(config_file) {
        Ok(text) => {
            let base = config_file.parent().unwrap_or(home);
            expand_paths(
                parse_toml(&text, &config_file.display().to_string())?,
                base,
                home,
                env,
            )?
        }
        Err(err) if err.kind() == ErrorKind::NotFound => Value::Table(Default::default()),
        Err(err) => return Err(format!("{}: {err}", config_file.display())),
    };

    let mut settings = build(merge(user, builtin), &config_file.display().to_string())?;
    apply_stellatlas_paths(&mut settings.paths, env);
    Ok(settings)
}

fn apply_stellatlas_paths(paths: &mut Paths, env: &RuntimeEnv) {
    if let Some(dir) = env.stellatlas_share_dir() {
        paths.env_file = dir.join("env.toml");
        paths.workflows_dir = dir.join("workflows");
    }
    if let Some(dir) = env.stellatlas_output_dir() {
        paths.output_dir = dir;
    }
    if let Some(dir) = env.stellatlas_logs_dir() {
        paths.logs_dir = dir;
    }
}

fn parse_toml(text: &str, file: &str) -> Result<Value, String> {
    toml::from_str(text).map_err(|err| format!("{file}: {err}"))
}

fn build(value: Value, file: &str) -> Result<Settings, String> {
    value.try_into().map_err(|err| format!("{file}: {err}"))
}

fn merge(user: Value, builtin: Value) -> Value {
    match (user, builtin) {
        (Value::Table(mut user), Value::Table(builtin)) => {
            for (key, value) in builtin {
                let merged = match user.remove(&key) {
                    Some(existing) => merge(existing, value),
                    None => value,
                };
                user.insert(key, merged);
            }
            Value::Table(user)
        }
        (user, _) => user,
    }
}

fn expand_paths(value: Value, base: &Path, home: &Path, env: &RuntimeEnv) -> Result<Value, String> {
    let mut table = match value {
        Value::Table(table) => table,
        _ => return Err("expected a table".to_string()),
    };
    if let Some(paths) = table.get_mut("paths").and_then(Value::as_table_mut) {
        for (key, value) in paths.iter_mut() {
            if let Some(text) = value.as_str() {
                let expanded = expand_path(text, base, home, env)
                    .map_err(|err| format!("paths.{key}: {err}"))?;
                *value = Value::String(expanded.to_string_lossy().into_owned());
            }
        }
    }
    Ok(Value::Table(table))
}

fn expand_path(raw: &str, base: &Path, home: &Path, env: &RuntimeEnv) -> Result<PathBuf, String> {
    let text = expand_vars(raw, env)?;
    let text = match text.strip_prefix("~/") {
        Some(rest) => home.join(rest).to_string_lossy().into_owned(),
        None => text,
    };
    let path = PathBuf::from(text);
    Ok(if path.is_absolute() {
        path
    } else {
        base.join(path)
    })
}

fn expand_vars(raw: &str, env: &RuntimeEnv) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = raw;
    while let Some(start) = rest.find("${") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let end = after
            .find('}')
            .ok_or_else(|| format!("unterminated ${{ in {raw:?}"))?;
        let expr = &after[..end];
        let (name, fallback) = match expr.split_once(":-") {
            Some((name, fallback)) => (name, Some(fallback)),
            None => (expr, None),
        };
        let value = env.var(name);
        let value = match value {
            Some(value) if !value.is_empty() => Some(value),
            // `:-` follows the shell and also falls back on an empty value.
            value => fallback.map(str::to_string).or(value),
        };
        match value {
            Some(value) => out.push_str(&value),
            None => return Err(format!("undefined variable {name} in {raw:?}")),
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}
