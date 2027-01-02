use std::path::{Path, PathBuf};

use serde_json::Value as Json;

pub(crate) fn workflows_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sim/workflows")
}

// The config path is fixed,
// so `XDG_CONFIG_HOME` is the only lever that isolates a test from the user's real configuration.
pub(crate) fn xdg_config_home(dir: &Path) -> PathBuf {
    dir.join("xdg")
}

pub(crate) fn write_config(dir: &Path) -> PathBuf {
    write_config_extra(dir, "")
}

// Lets a test override tool descriptions without restating hosts or paths.
pub(crate) fn write_config_extra(dir: &Path, extra: &str) -> PathBuf {
    write_config_for(dir, &workflows_dir(), extra)
}

pub(crate) fn write_config_for(dir: &Path, workflows: &Path, extra: &str) -> PathBuf {
    let config_dir = xdg_config_home(dir).join("comfyui-workflow-mcp");
    std::fs::create_dir_all(&config_dir).unwrap();

    let env_file = dir.join("env.toml");
    std::fs::write(
        &env_file,
        "[[hosts]]\nname = \"local\"\ndescription = \"test host\"\nbase_url = \"http://127.0.0.1:9\"\n",
    )
    .unwrap();

    let path = config_dir.join("config.toml");
    let body = format!(
        "log_level = \"info\"\n\n[paths]\nenv_file = \"{}\"\nlogs_dir = \"{}\"\noutput_dir = \"{}\"\nworkflows_dir = \"{}\"\n\n[timings]\ntimeout_seconds = 5\npoll_interval_ms = 20\n\n[descriptions]\n{}",
        env_file.display(),
        dir.join("logs").display(),
        dir.join("out").display(),
        workflows.display(),
        extra,
    );
    std::fs::write(&path, body).unwrap();
    path
}

pub(crate) fn write_host_url(dir: &Path, base_url: &str) {
    std::fs::write(
        dir.join("env.toml"),
        format!(
            "[[hosts]]\nname = \"local\"\ndescription = \"test host\"\nbase_url = \"{base_url}\"\n"
        ),
    )
    .unwrap();
}

pub(crate) fn history_body(files: &[(&str, &str)]) -> Vec<u8> {
    let images: Vec<Json> = files
        .iter()
        .map(|(filename, kind)| {
            serde_json::json!({
                "filename": filename,
                "subfolder": "",
                "type": kind,
            })
        })
        .collect();
    serde_json::to_vec(&serde_json::json!({
        "p1": {
            "outputs": { "7": { "images": images } },
            "status": { "status_str": "success", "completed": true, "messages": [] }
        }
    }))
    .unwrap()
}

// Appends a table after `[descriptions]`,
// a fresh header keeps the previous keys where they were,
// so a test can override one message without restating the rest.
pub(crate) fn append_to_config(dir: &Path, text: &str) {
    let path = xdg_config_home(dir)
        .join("comfyui-workflow-mcp")
        .join("config.toml");
    let mut body = std::fs::read_to_string(&path).unwrap();
    body.push_str("\n\n");
    body.push_str(text);
    std::fs::write(path, body).unwrap();
}
