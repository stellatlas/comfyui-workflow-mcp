//! Workflow discovery, validation, execution, and run artifacts.

#![warn(unreachable_pub)]

mod discovery;
mod error;
mod file;
mod overrides;
mod paths;
mod recipe;
mod run;

pub use discovery::{get_workflow_params, list_hosts, list_workflows};
pub use run::{RunOutcome, RunOutput, RunRequest, execute};
