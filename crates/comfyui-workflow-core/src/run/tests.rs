use std::future::pending;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use comfyui_workflow_config::builtin;

use super::pipeline::phase;
use super::{output_root, timeout_settings};
use crate::error::RunError;

#[tokio::test]
async fn a_phase_past_the_deadline_names_the_stage() {
    let messages = builtin();
    let err = phase::<(), RunError>(
        Instant::now(),
        Duration::from_secs(300),
        &messages.run.stage_upload,
        pending(),
    )
    .await
    .unwrap_err();

    assert_eq!(
        err.to_string(),
        "timed out after 300s while uploading files"
    );
}

#[test]
fn absolute_output_path_is_kept() {
    assert_eq!(
        output_root(
            Some("/data/out"),
            Path::new("/cfg/out"),
            Path::new("/home/u"),
            builtin()
        )
        .unwrap(),
        PathBuf::from("/data/out")
    );
}

#[test]
fn tilde_expands_to_home() {
    assert_eq!(
        output_root(
            Some("~/images"),
            Path::new("/cfg/out"),
            Path::new("/home/u"),
            builtin()
        )
        .unwrap(),
        PathBuf::from("/home/u/images")
    );
    assert_eq!(
        output_root(
            Some("~"),
            Path::new("/cfg/out"),
            Path::new("/home/u"),
            builtin()
        )
        .unwrap(),
        PathBuf::from("/home/u")
    );
    assert!(
        output_root(
            Some("~x"),
            Path::new("/cfg/out"),
            Path::new("/home/u"),
            builtin()
        )
        .is_err()
    );
}

#[test]
fn relative_and_empty_are_rejected() {
    for raw in ["out", "", "   "] {
        assert!(
            output_root(
                Some(raw),
                Path::new("/cfg/out"),
                Path::new("/home/u"),
                builtin()
            )
            .is_err()
        );
    }
}

#[test]
fn timeout_must_be_positive_and_fit_the_timer() {
    let messages = builtin();
    assert!(
        timeout_settings(0, messages)
            .unwrap_err()
            .contains("timeout_seconds must be greater than 0")
    );
    assert!(
        timeout_settings(u64::MAX, messages)
            .unwrap_err()
            .contains("timeout_seconds is too large")
    );
    assert!(timeout_settings(5, messages).is_ok());
}

#[test]
fn omitting_the_override_falls_back_to_the_configured_root() {
    assert_eq!(
        output_root(None, Path::new("/cfg/out"), Path::new("/home/u"), builtin()).unwrap(),
        PathBuf::from("/cfg/out")
    );
    assert_eq!(
        output_root(
            Some("/other"),
            Path::new("/cfg/out"),
            Path::new("/home/u"),
            builtin()
        )
        .unwrap(),
        PathBuf::from("/other")
    );
}
