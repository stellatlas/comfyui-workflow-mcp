//! Startup only.
//! The tool surface re-reads the configuration and rescans the workflows on every call,
//! so a workflow added minutes ago works without a restart.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use tracing::{Level, debug, enabled, error, info};

use comfyui_workflow_comfy::Client;
use comfyui_workflow_config as config;

use crate::logging::{init as init_logging, level_filter};

pub(crate) async fn run() -> ExitCode {
    let config = match config::load_unlogged() {
        Ok(config) => config,
        Err(err) => {
            // The logger needs `logs_dir`, so a configuration failure can only go to stderr.
            eprintln!("{err}");
            return ExitCode::FAILURE;
        }
    };
    let setting = &config.setting;
    init_logging(&setting.paths.logs_dir, level_filter(setting.log_level));

    // The configuration path is fixed, so the log names it once instead of tagging every value.
    info!("config           $XDG_CONFIG_HOME/comfyui-workflow-mcp/config.toml");
    info!("log_level        {}", setting.log_level.as_str());
    info!("env_file         {}", setting.paths.env_file.display());
    info!("logs_dir         {}", setting.paths.logs_dir.display());
    info!("output_dir       {}", setting.paths.output_dir.display());
    info!("workflows_dir    {}", setting.paths.workflows_dir.display());
    info!("timeout_seconds  {}", setting.timings.timeout_seconds);
    info!("poll_interval_ms {}", setting.timings.poll_interval_ms);

    // No connection at startup: every spawn would pay a round trip per host.
    // The debug probe tells a wrong address apart from wrong workflow parameters.
    if enabled!(Level::DEBUG) {
        for host in config.workflows.hosts() {
            match Client::new(&host.base_url) {
                Ok(client) => match client.system_stats().await {
                    Ok(version) => {
                        debug!(
                            "base_url         {} reachable, comfyui {version}",
                            host.name
                        )
                    }
                    Err(err) => debug!("base_url         {} unreachable: {err}", host.name),
                },
                Err(err) => debug!("base_url         {} client init failed: {err}", host.name),
            }
        }
    }

    if let Err(err) = prepare_output_dir(&setting.paths.output_dir) {
        error!(
            "output_dir {} is not writable: {err}",
            setting.paths.output_dir.display()
        );
        return ExitCode::FAILURE;
    }

    log_hosts(&config);

    crate::tool::serve().await
}

// A broken workflow is left out of the set and the others keep working:
// one author's typo must not take down the server.
// Startup reports the initial reasons; later reloads report only new ones.
fn log_hosts(config: &config::Config) {
    let workflows = &config.workflows;

    config::report_broken(workflows);

    for host in workflows.hosts() {
        info!("  host {}  {}", host.name, host.description);
        for workflow in workflows.of_host(&host.name) {
            info!(
                "    {}  ok  {} params ({} required)",
                workflow.name,
                workflow.manifest.params.len(),
                workflow
                    .manifest
                    .params
                    .values()
                    .filter(|p| p.required())
                    .count()
            );
        }
    }
    info!(
        "{} workflows on {} hosts ready",
        workflows.count(),
        workflows.hosts().len()
    );
}

// Probed once at startup: a read-only mount must surface here, not after a 30 second run.
fn prepare_output_dir(root: &Path) -> Result<(), String> {
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let (probe, mut file) = create_probe(root)?;
    let write_result = file.write_all(b"ok").map_err(|e| e.to_string());
    drop(file);
    let remove_result = match std::fs::remove_file(&probe) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err.to_string()),
    };
    write_result?;
    remove_result
}

fn create_probe(root: &Path) -> Result<(PathBuf, std::fs::File), String> {
    for attempt in 0..100 {
        let path = root.join(format!(".write-probe-{}-{attempt}", std::process::id()));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(file) => return Ok((path, file)),
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err.to_string()),
        }
    }
    Err("too many write-probe files in output_dir".to_string())
}

#[cfg(test)]
mod tests {
    use super::prepare_output_dir;
    use std::fs;
    use std::path::Path;
    use std::sync::{Arc, Barrier};
    use std::thread;
    use tempfile::TempDir;

    fn probe_names(dir: &Path) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn concurrent_probes_share_a_directory_without_collisions() {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("out");
        fs::create_dir_all(&root).unwrap();
        let barrier = Arc::new(Barrier::new(8));

        let threads: Vec<_> = (0..8)
            .map(|_| {
                let root = root.clone();
                let barrier = Arc::clone(&barrier);
                thread::spawn(move || {
                    barrier.wait();
                    prepare_output_dir(&root)
                })
            })
            .collect();
        for thread in threads {
            thread.join().unwrap().unwrap();
        }

        let leftovers = probe_names(&root);
        assert!(leftovers.is_empty(), "leftover probes: {leftovers:?}");
    }

    #[test]
    fn probe_skips_an_existing_candidate_name() {
        let dir = TempDir::new().unwrap();
        let occupied = dir
            .path()
            .join(format!(".write-probe-{}-0", std::process::id()));
        fs::write(&occupied, b"keep").unwrap();

        prepare_output_dir(dir.path()).unwrap();

        assert_eq!(fs::read(&occupied).unwrap(), b"keep");
        assert_eq!(
            probe_names(dir.path()),
            vec![occupied.file_name().unwrap().to_string_lossy().into_owned()]
        );
    }
}
