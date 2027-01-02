//! One run is one directory of artifacts:
//! the result records that directory and the files actually present there,
//! and failures keep the same directory listing when it already exists.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value as Json;

use crate::error::{ParamError, RunError};
use crate::recipe;
use crate::run::artifacts::WORKFLOW_NAME;
use comfyui_workflow_comfy::ComfyError;
use comfyui_workflow_config::Messages;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunOutput {
    pub dir: PathBuf,
    pub files: Vec<String>,
}

impl RunOutput {
    /// The directory is the source of truth for artifacts:
    /// listing what is actually there keeps success and partial failures consistent.
    pub(crate) fn from_dir(dir: &Path) -> Self {
        // Listing is best-effort so an unreadable directory cannot hide the run's original error.
        let mut files: Vec<String> = fs::read_dir(dir)
            .map(|entries| {
                entries
                    .filter_map(Result::ok)
                    .filter(|entry| entry.file_type().is_ok_and(|ty| ty.is_file()))
                    .map(|entry| entry.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        files.sort_by(|left, right| {
            let rank = |name: &str| match name {
                name if name == recipe::SNAPSHOT_NAME => 0,
                WORKFLOW_NAME => 1,
                _ => 2,
            };
            rank(left).cmp(&rank(right)).then_with(|| left.cmp(right))
        });
        Self {
            dir: dir.to_path_buf(),
            files,
        }
    }
}

#[derive(Debug)]
pub enum RunOutcome {
    Success(RunOutput),
    Failure {
        errors: Vec<String>,
        output: Option<RunOutput>,
    },
}

impl RunOutcome {
    pub(super) fn failure(errors: Vec<String>, output: Option<RunOutput>) -> Self {
        Self::Failure { errors, output }
    }

    pub fn is_error(&self) -> bool {
        matches!(self, Self::Failure { .. })
    }

    pub fn to_json(&self) -> Json {
        match self {
            Self::Success(output) => structured_run(Some(output), &[]),
            Self::Failure { errors, output } => structured_run(output.as_ref(), errors),
        }
    }
}

#[derive(Serialize)]
struct StructuredRun<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    output_dir: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    files: Option<&'a [String]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    errors: Option<&'a [String]>,
}

fn structured_run(output: Option<&RunOutput>, errors: &[String]) -> Json {
    let files = output
        .map(|output| output.files.as_slice())
        .filter(|files| !files.is_empty());
    serde_json::to_value(StructuredRun {
        output_dir: output.map(|output| output.dir.display().to_string()),
        files,
        errors: (!errors.is_empty()).then_some(errors),
    })
    .expect("run output is serializable")
}

#[derive(Debug)]
pub(crate) struct RunFailure {
    error: RunError,
    output: Option<RunOutput>,
}

impl RunFailure {
    fn new(error: RunError) -> Self {
        Self {
            error,
            output: None,
        }
    }

    pub(crate) fn with_output(error: RunError, output: RunOutput) -> Self {
        Self {
            error,
            output: Some(output),
        }
    }

    pub(crate) fn render_errors(&self, messages: &Messages) -> Vec<String> {
        self.error.render_errors(messages)
    }

    pub(crate) fn output(&self) -> Option<&RunOutput> {
        self.output.as_ref()
    }
}

impl From<RunError> for RunFailure {
    fn from(error: RunError) -> Self {
        Self::new(error)
    }
}

impl From<ParamError> for RunFailure {
    fn from(value: ParamError) -> Self {
        Self::new(value.into())
    }
}

impl From<ComfyError> for RunFailure {
    fn from(value: ComfyError) -> Self {
        Self::new(value.into())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn output(files: &[&str]) -> RunOutput {
        RunOutput {
            dir: PathBuf::from("/tmp/out"),
            files: files.iter().map(|name| (*name).to_string()).collect(),
        }
    }

    #[test]
    fn outcome_json_omits_empty_files_and_errors() {
        assert_eq!(
            RunOutcome::Success(output(&["recipe.json"])).to_json(),
            json!({ "output_dir": "/tmp/out", "files": ["recipe.json"] })
        );
        assert_eq!(
            RunOutcome::Success(output(&[])).to_json(),
            json!({ "output_dir": "/tmp/out" })
        );
    }

    #[test]
    fn failure_outcome_json_keeps_output_and_errors() {
        assert_eq!(
            RunOutcome::Failure {
                errors: vec!["boom".to_string()],
                output: None,
            }
            .to_json(),
            json!({ "errors": ["boom"] })
        );
        assert_eq!(
            RunOutcome::Failure {
                errors: vec!["boom".to_string()],
                output: Some(output(&[])),
            }
            .to_json(),
            json!({ "output_dir": "/tmp/out", "errors": ["boom"] })
        );
        assert!(
            RunOutcome::Failure {
                errors: vec!["boom".to_string()],
                output: None,
            }
            .is_error()
        );
        assert!(!RunOutcome::Success(output(&[])).is_error());
    }

    #[test]
    fn run_output_lists_actual_files_with_metadata_first() {
        let root = tempfile::tempdir().unwrap();
        for name in ["1.png", "workflow.json", "0.png", "recipe.json"] {
            fs::write(root.path().join(name), b"x").unwrap();
        }

        assert_eq!(
            RunOutput::from_dir(root.path()).files,
            vec![
                "recipe.json".to_string(),
                "workflow.json".to_string(),
                "0.png".to_string(),
                "1.png".to_string()
            ]
        );
    }
}
