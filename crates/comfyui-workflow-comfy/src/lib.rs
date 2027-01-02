//! The wire protocol is mirrored, not modelled:
//! a submit counts as success only when ComfyUI answered 200 with empty `node_errors`,
//! and its error bodies are forwarded unchanged (measured, see `docs/probe.md`).
//! The address comes from `env.toml`, never from the tool arguments.

#![warn(unreachable_pub)]

mod client;
mod error;
mod models;
mod protocol;
mod retry;

#[cfg(test)]
mod client_tests;

#[cfg(any(test, feature = "test-support"))]
#[doc(hidden)]
pub mod test_support;

pub use client::Client;
pub use error::{ComfyError, Stage};
pub use models::{DownloadResponse, HistoryEntry, RemoteFile, RemoteKind, Status, SubmitOk};
pub use protocol::collect_files;
pub use retry::with_retry;
