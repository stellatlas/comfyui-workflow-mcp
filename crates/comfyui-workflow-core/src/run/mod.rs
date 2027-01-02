//! Running is one submission and one directory of artifacts:
//! the handler answers with the directory, the files actually present and any errors,
//! while the caller knows what it sent and the artifacts carry the values.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::{Map, Value as Json};

use comfyui_workflow_comfy::Client;
use comfyui_workflow_config::{self as config, LoadedConfig, Messages, Workflow, fill};

use crate::discovery;
use crate::paths;
use crate::recipe;
use crate::run::pipeline::RunTiming;

mod artifacts;
mod download;
mod pipeline;
mod result;
mod upload;

pub use result::{RunOutcome, RunOutput};

#[cfg(test)]
mod download_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod upload_tests;

#[derive(Debug)]
pub struct RunRequest {
    pub host_name: Option<String>,
    pub workflow_name: Option<String>,
    pub recipe_file: Option<String>,
    pub params: Option<Map<String, Json>>,
    pub output_path: Option<String>,
    pub timeout_seconds: Option<u64>,
}

struct PreparedRun<'a> {
    client: Client,
    workflow: &'a Workflow,
    params: Map<String, Json>,
    root: PathBuf,
    timing: RunTiming,
}

pub async fn execute(request: RunRequest) -> RunOutcome {
    let loaded = match config::load() {
        Ok(loaded) => loaded,
        Err(err) => return RunOutcome::failure(vec![err], None),
    };
    let messages = &loaded.settings.messages;
    let PreparedRun {
        client,
        workflow,
        params,
        root,
        timing,
    } = match prepare(&loaded, request) {
        Ok(prepared) => prepared,
        Err(errors) => return RunOutcome::failure(errors, None),
    };

    tracing::info!(
        host = %workflow.host,
        workflow = %workflow.name,
        "run"
    );
    match crate::run::pipeline::execute_run(&client, workflow, &params, &root, timing, messages)
        .await
    {
        Ok(output) => RunOutcome::Success(output),
        Err(failure) => {
            RunOutcome::failure(failure.render_errors(messages), failure.output().cloned())
        }
    }
}

fn prepare<'a>(
    loaded: &'a LoadedConfig,
    request: RunRequest,
) -> Result<PreparedRun<'a>, Vec<String>> {
    let RunRequest {
        host_name,
        workflow_name,
        recipe_file,
        params: explicit_params,
        output_path,
        timeout_seconds: explicit_timeout,
    } = request;
    let messages = &loaded.settings.messages;

    let recipe = match recipe_file.as_deref() {
        Some(raw) => recipe::load(raw).map_err(|err| vec![err.render(messages)])?,
        None => recipe::Recipe::default(),
    };
    let recipe::Recipe {
        host_name: recipe_host,
        workflow_name: recipe_workflow,
        params: recipe_params,
        output_path: recipe_output,
        timeout_seconds: recipe_timeout,
    } = recipe;

    let (host_name, workflow_name) =
        match (host_name.or(recipe_host), workflow_name.or(recipe_workflow)) {
            (Some(host_name), Some(workflow_name)) => (host_name, workflow_name),
            (host_name, workflow_name) => {
                let mut errors = Vec::new();
                if host_name.is_none() {
                    errors.push(missing_arg("host_name", messages));
                }
                if workflow_name.is_none() {
                    errors.push(missing_arg("workflow_name", messages));
                }
                return Err(errors);
            }
        };

    let host =
        discovery::find_host(&loaded.workflows, &host_name, messages).map_err(|err| vec![err])?;
    let workflow =
        discovery::find_workflow(&loaded.workflows, &host_name, &workflow_name, messages)
            .map_err(|err| vec![err])?;

    // The TLS backend follows the URL scheme,
    // so the client is rebuilt with the configuration:
    // a run takes tens of seconds, which makes this negligible.
    let client = Client::new(&host.base_url).map_err(|err| vec![err.render(messages)])?;

    let root = output_root(
        output_path.as_deref().or(recipe_output.as_deref()),
        &loaded.settings.paths.output_dir,
        &paths::user_home_dir(),
        messages,
    )
    .map_err(|err| vec![err])?;

    let timeout_seconds = explicit_timeout
        .or(recipe_timeout)
        .unwrap_or(loaded.settings.timings.timeout_seconds);
    let (timeout, deadline) =
        timeout_settings(timeout_seconds, messages).map_err(|err| vec![err])?;
    let poll_interval = Duration::from_millis(loaded.settings.timings.poll_interval_ms);
    let params = recipe::merge_params(&recipe_params, explicit_params.as_ref());

    Ok(PreparedRun {
        client,
        workflow,
        params,
        root,
        timing: RunTiming {
            deadline,
            timeout,
            poll_interval,
        },
    })
}

fn timeout_settings(seconds: u64, messages: &Messages) -> Result<(Duration, Instant), String> {
    if seconds == 0 {
        return Err(fill(
            &messages.tools.timeout_must_be_positive,
            &[("value", "0")],
        ));
    }
    let timeout = Duration::from_secs(seconds);
    let deadline = Instant::now().checked_add(timeout).ok_or_else(|| {
        fill(
            &messages.tools.timeout_too_large,
            &[("value", &seconds.to_string())],
        )
    })?;
    Ok((timeout, deadline))
}

fn missing_arg(key: &str, messages: &Messages) -> String {
    fill(&messages.tools.missing_arg, &[("key", key)])
}

fn output_root(
    raw: Option<&str>,
    default_root: &Path,
    home: &Path,
    messages: &Messages,
) -> Result<PathBuf, String> {
    let Some(raw) = raw else {
        return Ok(default_root.to_path_buf());
    };
    let raw = raw.trim();
    if raw.is_empty() {
        return Err(messages.tools.output_path_empty.clone());
    }

    paths::local_path(raw, home)
        .ok_or_else(|| fill(&messages.tools.output_path_not_absolute, &[("raw", raw)]))
}
