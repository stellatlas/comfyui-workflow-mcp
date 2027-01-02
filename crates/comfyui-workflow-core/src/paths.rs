//! Local input paths resolve only from an absolute path or `~/`:
//! the server's cwd is set by its spawner, not by the caller.
//! `HOME` is the one environment variable still read for paths;
//! config expansion has already turned every configured path into an absolute one before it gets here.

use std::fs::Metadata;
use std::io;
use std::path::{Path, PathBuf};

fn expand_tilde(raw: &str, home: &Path) -> PathBuf {
    if raw == "~" {
        home.to_path_buf()
    } else if let Some(rest) = raw.strip_prefix("~/") {
        home.join(rest)
    } else {
        PathBuf::from(raw)
    }
}

pub(crate) fn local_path(raw: &str, home: &Path) -> Option<PathBuf> {
    let path = expand_tilde(raw, home);
    path.is_absolute().then_some(path)
}

pub(crate) fn user_home_dir() -> PathBuf {
    comfyui_workflow_config::home_dir().unwrap_or_else(|| PathBuf::from("/"))
}

pub(crate) enum LocalFileError {
    NotFound,
    NotAFile,
    Read(io::Error),
}

pub(crate) fn regular_file_metadata(path: &Path) -> Result<Metadata, LocalFileError> {
    let metadata = std::fs::metadata(path).map_err(|err| match err.kind() {
        io::ErrorKind::NotFound => LocalFileError::NotFound,
        _ => LocalFileError::Read(err),
    })?;
    if !metadata.is_file() {
        return Err(LocalFileError::NotAFile);
    }
    Ok(metadata)
}
