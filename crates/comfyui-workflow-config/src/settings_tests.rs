use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;
use toml::Value;

use super::builtin::CONFIG_TOML;
use super::runtime_env::RuntimeEnv;
use super::settings::{LogLevel, Settings, load_settings_from_file, load_with_runtime_env};

fn write_config(dir: &Path, text: &str) -> PathBuf {
    let path = dir.join("comfyui-workflow-mcp").join("config.toml");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, text).unwrap();
    path
}

fn builtin_raw() -> Value {
    toml::from_str(CONFIG_TOML).unwrap()
}

fn builtin_setting(home: &Path) -> Settings {
    load_settings_from_file(&home.join("missing.toml"), home, &RuntimeEnv::empty()).unwrap()
}

#[test]
fn builtin_paths_are_absolute_and_fully_expanded() {
    let home = TempDir::new().unwrap();
    let config = builtin_setting(home.path());

    for path in [
        &config.paths.env_file,
        &config.paths.logs_dir,
        &config.paths.output_dir,
        &config.paths.workflows_dir,
    ] {
        assert!(path.is_absolute(), "{path:?} is not absolute");
        assert!(
            !path.to_string_lossy().contains("${"),
            "{path:?} still has a placeholder"
        );
    }
}

#[test]
fn builtin_paths_follow_the_variables_the_file_names() {
    let home = TempDir::new().unwrap();
    let data = home.path().join("data");
    let cache = home.path().join("cache");
    let state = home.path().join("state");
    let env = RuntimeEnv::from_pairs([
        ("XDG_DATA_HOME", data.display().to_string()),
        ("XDG_CACHE_HOME", cache.display().to_string()),
        ("XDG_STATE_HOME", state.display().to_string()),
    ]);
    let config =
        load_settings_from_file(&home.path().join("missing.toml"), home.path(), &env).unwrap();
    let raw = builtin_raw();

    let pairs = [
        (
            "workflows_dir",
            &config.paths.workflows_dir,
            "XDG_DATA_HOME",
            &data,
        ),
        (
            "output_dir",
            &config.paths.output_dir,
            "XDG_CACHE_HOME",
            &cache,
        ),
        ("logs_dir", &config.paths.logs_dir, "XDG_STATE_HOME", &state),
    ];
    for (key, path, variable, expected) in pairs {
        let template = raw["paths"][key].as_str().unwrap();
        if template.contains(variable) {
            assert!(
                path.starts_with(expected),
                "{key} should start with {variable}"
            );
        }
    }
}

#[test]
fn missing_user_file_gives_the_builtin() {
    let home = TempDir::new().unwrap();
    let empty = write_config(home.path(), "");
    let missing = home
        .path()
        .join("comfyui-workflow-mcp")
        .join("nothing.toml");

    let from_missing =
        load_settings_from_file(&missing, home.path(), &RuntimeEnv::empty()).unwrap();
    let from_empty = load_settings_from_file(&empty, home.path(), &RuntimeEnv::empty()).unwrap();

    assert_eq!(from_missing, from_empty);
}

#[test]
fn user_file_overrides_only_what_it_sets() {
    let home = TempDir::new().unwrap();
    let file = write_config(home.path(), "log_level = \"debug\"\n");
    let config = load_settings_from_file(&file, home.path(), &RuntimeEnv::empty()).unwrap();
    let builtin = builtin_setting(home.path());

    assert_eq!(config.log_level, LogLevel::Debug);
    assert_eq!(config.paths, builtin.paths);
    assert_eq!(config.timings, builtin.timings);
    assert_eq!(config.descriptions, builtin.descriptions);
}

#[test]
fn relative_path_resolves_against_the_declaring_file() {
    let home = TempDir::new().unwrap();
    let file = write_config(home.path(), "[paths]\noutput_dir = \"out\"\n");
    let config = load_settings_from_file(&file, home.path(), &RuntimeEnv::empty()).unwrap();

    assert_eq!(config.paths.output_dir, file.parent().unwrap().join("out"));
}

#[test]
fn tilde_resolves_to_home() {
    let home = TempDir::new().unwrap();
    let file = write_config(home.path(), "[paths]\noutput_dir = \"~/pics\"\n");
    let config = load_settings_from_file(&file, home.path(), &RuntimeEnv::empty()).unwrap();

    assert_eq!(config.paths.output_dir, home.path().join("pics"));
}

#[test]
fn variable_is_expanded() {
    let home = TempDir::new().unwrap();
    let file = write_config(home.path(), "[paths]\noutput_dir = \"${A_VAR}/out\"\n");
    let env = RuntimeEnv::from_pairs([("A_VAR", "/tmp/a-var".to_string())]);
    let config = load_settings_from_file(&file, home.path(), &env).unwrap();

    assert_eq!(config.paths.output_dir, PathBuf::from("/tmp/a-var/out"));
}

#[test]
fn undefined_variable_is_rejected() {
    let home = TempDir::new().unwrap();
    let file = write_config(
        home.path(),
        "[paths]\noutput_dir = \"${NO_SUCH_VAR}/out\"\n",
    );
    let error = load_settings_from_file(&file, home.path(), &RuntimeEnv::empty()).unwrap_err();

    assert!(error.contains("NO_SUCH_VAR"), "{error}");
}

#[test]
fn variable_default_is_used_when_unset() {
    let home = TempDir::new().unwrap();
    let file = write_config(
        home.path(),
        "[paths]\noutput_dir = \"${NO_SUCH_VAR:-fallback}\"\n",
    );
    let config = load_settings_from_file(&file, home.path(), &RuntimeEnv::empty()).unwrap();

    assert_eq!(
        config.paths.output_dir,
        file.parent().unwrap().join("fallback")
    );
}

#[test]
fn variable_default_is_used_when_empty() {
    let home = TempDir::new().unwrap();
    let file = write_config(
        home.path(),
        "[paths]\noutput_dir = \"${A_VAR:-fallback}\"\n",
    );
    let env = RuntimeEnv::from_pairs([("A_VAR", String::new())]);
    let config = load_settings_from_file(&file, home.path(), &env).unwrap();

    assert_eq!(
        config.paths.output_dir,
        file.parent().unwrap().join("fallback")
    );
}

#[test]
fn variable_wins_over_its_default() {
    let home = TempDir::new().unwrap();
    let file = write_config(
        home.path(),
        "[paths]\noutput_dir = \"${A_VAR:-fallback}\"\n",
    );
    let env = RuntimeEnv::from_pairs([("A_VAR", "/tmp/a-var".to_string())]);
    let config = load_settings_from_file(&file, home.path(), &env).unwrap();

    assert_eq!(config.paths.output_dir, PathBuf::from("/tmp/a-var"));
}

#[test]
fn unknown_key_is_rejected() {
    let home = TempDir::new().unwrap();
    let file = write_config(home.path(), "nope = 1\n");
    let error = load_settings_from_file(&file, home.path(), &RuntimeEnv::empty()).unwrap_err();

    assert!(error.contains("nope"), "{error}");
}

#[test]
fn invalid_log_level_is_rejected() {
    let home = TempDir::new().unwrap();
    let file = write_config(home.path(), "log_level = \"verbose\"\n");
    let error = load_settings_from_file(&file, home.path(), &RuntimeEnv::empty()).unwrap_err();

    assert!(error.contains("verbose"), "{error}");
    assert!(error.contains("unknown variant"), "{error}");
}

#[test]
fn broken_toml_is_rejected() {
    let home = TempDir::new().unwrap();
    let file = write_config(home.path(), "log_level = \n");
    let error = load_settings_from_file(&file, home.path(), &RuntimeEnv::empty()).unwrap_err();

    assert!(error.contains(&file.display().to_string()), "{error}");
}

#[test]
fn config_path_prefers_stellatlas_over_xdg_and_home() {
    let home = TempDir::new().unwrap();
    let host_base = home.path().join("host-config");
    let xdg = home.path().join("xdg");
    let config = host_base.join("comfyui-workflow-mcp/config.toml");
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(&config, "log_level = \"debug\"\n").unwrap();
    let env = RuntimeEnv::from_pairs([
        ("STELLATLAS_CONFIG_PATH", host_base.display().to_string()),
        ("XDG_CONFIG_HOME", xdg.display().to_string()),
    ]);

    let loaded = load_with_runtime_env(home.path(), &env).unwrap();

    assert_eq!(loaded.config_file, config);
    assert_eq!(loaded.settings.log_level, LogLevel::Debug);
}

#[test]
fn config_path_falls_back_to_xdg_then_home() {
    let home = TempDir::new().unwrap();
    let xdg = home.path().join("xdg");
    let env = RuntimeEnv::from_pairs([("XDG_CONFIG_HOME", xdg.display().to_string())]);

    let loaded = load_with_runtime_env(home.path(), &env).unwrap();
    assert_eq!(
        loaded.config_file,
        xdg.join("comfyui-workflow-mcp/config.toml")
    );

    let resolved = load_with_runtime_env(home.path(), &RuntimeEnv::empty())
        .unwrap()
        .config_file;
    assert_eq!(
        resolved,
        home.path().join(".config/comfyui-workflow-mcp/config.toml")
    );
}

#[test]
fn empty_stellatlas_config_path_falls_back_to_xdg() {
    let home = TempDir::new().unwrap();
    let xdg = home.path().join("xdg");
    let env = RuntimeEnv::from_pairs([
        ("STELLATLAS_CONFIG_PATH", String::new()),
        ("XDG_CONFIG_HOME", xdg.display().to_string()),
    ]);

    let loaded = load_with_runtime_env(home.path(), &env).unwrap();

    assert_eq!(
        loaded.config_file,
        xdg.join("comfyui-workflow-mcp/config.toml")
    );
}

#[test]
fn stellatlas_paths_override_config_with_namespace() {
    let home = TempDir::new().unwrap();
    let file = write_config(
        home.path(),
        "[paths]\nenv_file = \"/from-config/env.toml\"\nlogs_dir = \"/from-config/logs\"\noutput_dir = \"/from-config/out\"\nworkflows_dir = \"/from-config/workflows\"\n",
    );
    let share = home.path().join("host-share");
    let cache = home.path().join("host-cache");
    let state = home.path().join("host-state");
    let env = RuntimeEnv::from_pairs([
        ("STELLATLAS_SHARE_PATH", share.display().to_string()),
        ("STELLATLAS_CACHE_PATH", cache.display().to_string()),
        ("STELLATLAS_STATE_PATH", state.display().to_string()),
    ]);

    let config = load_settings_from_file(&file, home.path(), &env).unwrap();

    assert_eq!(
        config.paths.env_file,
        share.join("comfyui-workflow-mcp/env.toml")
    );
    assert_eq!(
        config.paths.workflows_dir,
        share.join("comfyui-workflow-mcp/workflows")
    );
    assert_eq!(
        config.paths.output_dir,
        cache.join("comfyui-workflow-mcp/output")
    );
    assert_eq!(
        config.paths.logs_dir,
        state.join("comfyui-workflow-mcp/logs")
    );
}

#[test]
fn partial_stellatlas_paths_only_override_their_categories() {
    let home = TempDir::new().unwrap();
    let file = write_config(
        home.path(),
        "[paths]\nlogs_dir = \"/from-config/logs\"\noutput_dir = \"/from-config/out\"\n",
    );
    let cache = home.path().join("host-cache");
    let env = RuntimeEnv::from_pairs([
        ("STELLATLAS_SHARE_PATH", String::new()),
        ("STELLATLAS_CACHE_PATH", cache.display().to_string()),
        ("STELLATLAS_STATE_PATH", String::new()),
    ]);

    let config = load_settings_from_file(&file, home.path(), &env).unwrap();

    assert_eq!(
        config.paths.output_dir,
        cache.join("comfyui-workflow-mcp/output")
    );
    assert_eq!(config.paths.logs_dir, PathBuf::from("/from-config/logs"));
    assert_eq!(
        config.paths.env_file,
        home.path()
            .join(".local/share/comfyui-workflow-mcp/env.toml")
    );
    assert_eq!(
        config.paths.workflows_dir,
        home.path()
            .join(".local/share/comfyui-workflow-mcp/workflows")
    );
}

#[test]
fn unset_stellatlas_keeps_xdg_and_relative_config_paths() {
    let home = TempDir::new().unwrap();
    let file = write_config(home.path(), "[paths]\noutput_dir = \"out\"\n");
    let data = home.path().join("data");
    let state = home.path().join("state");
    let env = RuntimeEnv::from_pairs([
        ("XDG_DATA_HOME", data.display().to_string()),
        ("XDG_STATE_HOME", state.display().to_string()),
    ]);

    let config = load_settings_from_file(&file, home.path(), &env).unwrap();

    assert_eq!(config.paths.output_dir, file.parent().unwrap().join("out"));
    assert_eq!(
        config.paths.env_file,
        data.join("comfyui-workflow-mcp/env.toml")
    );
    assert_eq!(
        config.paths.logs_dir,
        state.join("comfyui-workflow-mcp/logs")
    );
    assert_eq!(
        config.paths.workflows_dir,
        data.join("comfyui-workflow-mcp/workflows")
    );
}
