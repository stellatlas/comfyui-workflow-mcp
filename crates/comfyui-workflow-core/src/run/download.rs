use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tokio::io::AsyncWriteExt;
use tokio::task::JoinSet;

use crate::error::RunError;
use crate::run::artifacts::{extension_of, slot_path};
use comfyui_workflow_comfy::with_retry;
use comfyui_workflow_comfy::{self as comfy, Client, ComfyError};
use comfyui_workflow_config::{Messages, fill};

// Four downloads in flight hide network latency without flooding a local ComfyUI.
const DOWNLOAD_CONCURRENCY: usize = 4;

enum DownloadError {
    Comfy(ComfyError),
    Io(String),
    Timeout,
}

impl DownloadError {
    fn retryable(&self) -> bool {
        matches!(self, Self::Comfy(err) if err.retryable())
    }

    fn render(&self, messages: &Messages, timeout_detail: &str) -> String {
        match self {
            Self::Comfy(err) => err.render(messages),
            Self::Io(detail) => detail.clone(),
            Self::Timeout => timeout_detail.to_string(),
        }
    }
}

struct DownloadSlot {
    file: comfy::RemoteFile,
    name: String,
    path: PathBuf,
}

#[derive(Default)]
struct BatchFailure {
    timed_out: bool,
    join_error: Option<String>,
}

impl BatchFailure {
    fn stop_reason(&self, timeout_detail: &str, messages: &Messages) -> String {
        self.join_error.clone().unwrap_or_else(|| {
            if self.timed_out {
                timeout_detail.to_string()
            } else {
                messages.run.download_skipped.clone()
            }
        })
    }
}

pub(crate) async fn download_all(
    client: &Client,
    remote: &[comfy::RemoteFile],
    dir: &Path,
    deadline: Instant,
    timeout: Duration,
    messages: &Messages,
) -> Result<(), RunError> {
    let slots: Vec<DownloadSlot> = remote
        .iter()
        .enumerate()
        .map(|(index, file)| {
            let ext = extension_of(&file.filename);
            let path = slot_path(dir, index, &ext);
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            DownloadSlot {
                file: file.clone(),
                name,
                path,
            }
        })
        .collect();

    let timeout_detail = RunError::Timeout {
        stage: messages.run.stage_download.clone(),
        seconds: timeout.as_secs(),
    }
    .render(messages);
    let mut outcomes: Vec<Option<Result<(), String>>> = (0..slots.len()).map(|_| None).collect();
    let mut stop_reason: Option<String> = None;

    for start in (0..slots.len()).step_by(DOWNLOAD_CONCURRENCY) {
        if stop_reason.is_some() {
            break;
        }
        let end = (start + DOWNLOAD_CONCURRENCY).min(slots.len());
        if let Some(failure) = run_batch(
            client,
            &slots[start..end],
            start,
            deadline,
            messages,
            &timeout_detail,
            &mut outcomes,
        )
        .await
        {
            stop_reason = Some(failure.stop_reason(&timeout_detail, messages));
        }
    }

    let failures = format_failures(&slots, &mut outcomes, stop_reason, messages);
    if failures.is_empty() {
        Ok(())
    } else {
        Err(RunError::Multiple(failures))
    }
}

async fn run_batch(
    client: &Client,
    slots: &[DownloadSlot],
    offset: usize,
    deadline: Instant,
    messages: &Messages,
    timeout_detail: &str,
    outcomes: &mut [Option<Result<(), String>>],
) -> Option<BatchFailure> {
    let mut tasks = JoinSet::new();
    for (local_index, slot) in slots.iter().enumerate() {
        let index = offset + local_index;
        let client = client.clone();
        let file = slot.file.clone();
        let path = slot.path.clone();
        tasks.spawn(async move {
            let result = download_one(&client, &file, &path, deadline).await;
            (index, result)
        });
    }

    let mut failure = BatchFailure::default();
    let mut failed = false;
    while let Some(joined) = tasks.join_next().await {
        match joined {
            Ok((index, Ok(()))) => outcomes[index] = Some(Ok(())),
            Ok((index, Err(err))) => {
                failed = true;
                if matches!(err, DownloadError::Timeout) {
                    failure.timed_out = true;
                }
                outcomes[index] = Some(Err(err.render(messages, timeout_detail)));
            }
            Err(err) => {
                failed = true;
                failure.join_error.get_or_insert_with(|| err.to_string());
            }
        }
    }
    failed.then_some(failure)
}

fn format_failures(
    slots: &[DownloadSlot],
    outcomes: &mut [Option<Result<(), String>>],
    stop_reason: Option<String>,
    messages: &Messages,
) -> Vec<String> {
    let skipped = stop_reason.unwrap_or_else(|| messages.run.download_skipped.clone());
    let mut failures = Vec::new();
    for (index, slot) in slots.iter().enumerate() {
        let error = match outcomes[index].take() {
            Some(Ok(())) => None,
            Some(Err(detail)) => Some(detail),
            None => Some(skipped.clone()),
        };
        if let Some(detail) = error {
            failures.push(fill(
                &messages.run.download_failed,
                &[
                    ("name", &slot.name),
                    ("path", &slot.path.display().to_string()),
                    ("detail", &detail),
                ],
            ));
        }
    }
    failures
}

async fn download_one(
    client: &Client,
    file: &comfy::RemoteFile,
    target: &Path,
    deadline: Instant,
) -> Result<(), DownloadError> {
    let result = with_retry(deadline, DownloadError::retryable, || {
        download_attempt(client, file, target, deadline)
    })
    .await;

    match result {
        Ok(bytes) => {
            tracing::info!(
                filename = %file.filename,
                subfolder = %file.subfolder,
                kind = file.kind.as_str(),
                bytes,
                "downloaded file"
            );
            Ok(())
        }
        Err(err) => {
            let timed_out = err.retryable() && Instant::now() >= deadline;
            remove_failed(target).await;
            if timed_out {
                Err(DownloadError::Timeout)
            } else {
                Err(err)
            }
        }
    }
}

async fn download_attempt(
    client: &Client,
    file: &comfy::RemoteFile,
    target: &Path,
    deadline: Instant,
) -> Result<u64, DownloadError> {
    let remaining = remaining_time(deadline)?;
    let mut response = tokio::time::timeout(remaining, client.download_response(file))
        .await
        .map_err(|_| DownloadError::Timeout)?
        .map_err(DownloadError::Comfy)?;

    // The run directory is new and each slot is unique; truncating lets a retry
    // reuse the same target even if an earlier cleanup could not remove its partial file.
    let remaining = remaining_time(deadline)?;
    let mut output = tokio::time::timeout(
        remaining,
        tokio::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(target),
    )
    .await
    .map_err(|_| DownloadError::Timeout)?
    .map_err(|err| DownloadError::Io(err.to_string()))?;

    let result = stream_to_file(&mut response, &mut output, deadline).await;
    drop(output);
    if result.is_err() {
        remove_failed(target).await;
    }
    result
}

async fn stream_to_file(
    response: &mut comfy::DownloadResponse,
    file: &mut tokio::fs::File,
    deadline: Instant,
) -> Result<u64, DownloadError> {
    let mut bytes = 0u64;
    loop {
        let remaining = remaining_time(deadline)?;
        let chunk = tokio::time::timeout(remaining, response.chunk())
            .await
            .map_err(|_| DownloadError::Timeout)?
            .map_err(DownloadError::Comfy)?;
        let Some(chunk) = chunk else {
            break;
        };
        let remaining = remaining_time(deadline)?;
        tokio::time::timeout(remaining, file.write_all(&chunk))
            .await
            .map_err(|_| DownloadError::Timeout)?
            .map_err(|err| DownloadError::Io(err.to_string()))?;
        bytes += chunk.len() as u64;
    }

    let remaining = remaining_time(deadline)?;
    tokio::time::timeout(remaining, file.flush())
        .await
        .map_err(|_| DownloadError::Timeout)?
        .map_err(|err| DownloadError::Io(err.to_string()))?;
    Ok(bytes)
}

fn remaining_time(deadline: Instant) -> Result<Duration, DownloadError> {
    let remaining = deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        Err(DownloadError::Timeout)
    } else {
        Ok(remaining)
    }
}

async fn remove_failed(path: &Path) {
    match tokio::fs::remove_file(path).await {
        Ok(()) => {}
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => {
            tracing::warn!(path = %path.display(), error = %err, "failed to remove partial output");
        }
    }
}
