//! Workflow discovery, validation, execution, and run artifacts.

#![warn(unreachable_pub)]

mod discovery;
mod error;
mod execution;
mod file;
mod home;
mod overrides;
mod recipe;
mod result;
mod run_workflow;

pub use discovery::{get_workflow_params, list_hosts, list_workflows};
pub use result::RunOutput;
pub use run_workflow::{RunOutcome, RunRequest, execute};
