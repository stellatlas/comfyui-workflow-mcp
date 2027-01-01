//! ComfyUI wire-level errors and their message rendering.

use std::fmt;

use comfyui_workflow_config::{Messages, builtin, fill};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Submit,
    Execution,
    Download,
    Upload,
    Check,
}

impl Stage {
    fn label(self, messages: &Messages) -> &str {
        let comfy = &messages.comfy;
        match self {
            Self::Submit => &comfy.stage_submit,
            Self::Execution => &comfy.stage_execution,
            Self::Download => &comfy.stage_download,
            Self::Upload => &comfy.stage_upload,
            Self::Check => &comfy.stage_check,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ComfyError {
    /// Network level, and the only error that names the address; the others are ComfyUI's own.
    Transport { url: String, detail: String },
    /// The deadline passed; ComfyUI usually finished anyway, its output directory holds the results.
    Timeout { prompt_id: String, seconds: u64 },
    /// ComfyUI's own error, forwarded verbatim: rewording it would hide the detail.
    Raw { stage: Stage, detail: String },
    /// Something in front of ComfyUI answered (a proxy's HTML page), not ComfyUI itself.
    HttpStatus {
        stage: Stage,
        status: u16,
        body: String,
    },
    /// ComfyUI has no such artifact: `/view` answered 404, and the body was empty.
    MissingFile { filename: String },
}

impl ComfyError {
    pub fn retryable(&self) -> bool {
        match self {
            Self::Transport { .. } => true,
            Self::HttpStatus { status, .. } => *status == 408 || *status == 429 || *status >= 500,
            Self::Timeout { .. } | Self::Raw { .. } | Self::MissingFile { .. } => false,
        }
    }

    pub fn render(&self, messages: &Messages) -> String {
        let comfy = &messages.comfy;
        match self {
            Self::Transport { url, detail } => {
                fill(&comfy.transport, &[("url", url), ("detail", detail)])
            }
            Self::Timeout { prompt_id, seconds } => fill(
                &comfy.timeout,
                &[("seconds", &seconds.to_string()), ("prompt_id", prompt_id)],
            ),
            Self::Raw { stage, detail } => fill(
                &comfy.raw,
                &[("stage", stage.label(messages)), ("detail", detail)],
            ),
            Self::HttpStatus {
                stage,
                status,
                body,
            } => fill(
                &comfy.http_status,
                &[
                    ("stage", stage.label(messages)),
                    ("status", &status.to_string()),
                    ("body", body),
                ],
            ),
            Self::MissingFile { filename } => fill(
                &comfy.missing_file,
                &[
                    ("stage", Stage::Download.label(messages)),
                    ("filename", filename),
                ],
            ),
        }
    }
}

impl fmt::Display for ComfyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.render(builtin()))
    }
}

impl std::error::Error for ComfyError {}

/// Cut to 500 bytes: a proxy's HTML page must not become the model's context.
pub(crate) fn preview_body(body: &str) -> String {
    const LIMIT: usize = 500;
    if body.len() <= LIMIT {
        return body.to_string();
    }
    let end = body.floor_char_boundary(LIMIT);
    format!("{}…", &body[..end])
}
