//! Startup only.
//! The tool surface re-reads the configuration and rescans the workflows on every call,
//! so a workflow added minutes ago works without a restart.

use std::process::ExitCode;

use tracing::{Level, debug, enabled, error, info};

use comfyui_workflow_comfy::Client;
use comfyui_workflow_config as config;

use logging::{init as init_logging, level_filter};

mod logging;
mod output_dir;

use output_dir::ensure_output_dir_writable;

pub(crate) async fn run() -> ExitCode {
    let config = match config::load_unlogged() {
        Ok(config) => config,
        Err(err) => {
            // The logger needs `logs_dir`, so a configuration failure can only go to stderr.
            eprintln!("{err}");
            return ExitCode::FAILURE;
        }
    };
    let settings = &config.settings;
    init_logging(&settings.paths.logs_dir, level_filter(settings.log_level));

    // The resolved path is logged once so a wrong or missing override is visible immediately.
    info!("config           {}", config.config_file.display());
    info!("log_level        {}", settings.log_level.as_str());
    info!("env_file         {}", settings.paths.env_file.display());
    info!("logs_dir         {}", settings.paths.logs_dir.display());
    info!("output_dir       {}", settings.paths.output_dir.display());
    info!(
        "workflows_dir    {}",
        settings.paths.workflows_dir.display()
    );
    info!("timeout_seconds  {}", settings.timings.timeout_seconds);
    info!("poll_interval_ms {}", settings.timings.poll_interval_ms);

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

    if let Err(err) = ensure_output_dir_writable(&settings.paths.output_dir) {
        error!(
            "output_dir {} is not writable: {err}",
            settings.paths.output_dir.display()
        );
        return ExitCode::FAILURE;
    }

    log_hosts(&config);

    crate::tool::serve().await
}

// A broken workflow is left out of the set and the others keep working:
// one author's typo must not take down the server.
// Startup reports the initial reasons; later reloads report only new ones.
fn log_hosts(config: &config::LoadedConfig) {
    let workflows = &config.workflows;

    config::report_broken(workflows);

    for host in workflows.hosts() {
        info!("  host {}  {}", host.name, host.description);
        for workflow in workflows.workflows_for_host(&host.name) {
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
