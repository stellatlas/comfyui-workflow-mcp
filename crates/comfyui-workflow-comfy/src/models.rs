use bytes::Bytes;
use serde_json::Value as Json;

use crate::error::ComfyError;
use crate::protocol::error_chain;

#[derive(Debug, Clone, PartialEq)]
pub struct SubmitOk {
    pub prompt_id: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HistoryEntry {
    pub outputs: Json,
    pub status: Status,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Status {
    pub status_str: String,
    pub completed: bool,
    pub messages: Vec<Json>,
}

impl Status {
    pub fn execution_error(&self) -> Option<String> {
        self.messages.iter().find_map(|msg| {
            let pair = msg.as_array()?;
            if pair.first()?.as_str()? != "execution_error" {
                return None;
            }
            Some(match pair.get(1) {
                Some(detail) => serde_json::to_string_pretty(detail).ok()?,
                None => msg.to_string(),
            })
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteKind {
    Output,
    Temp,
}

impl RemoteKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Output => "output",
            Self::Temp => "temp",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteFile {
    pub filename: String,
    pub subfolder: String,
    pub kind: RemoteKind,
}

pub struct DownloadResponse {
    response: reqwest::Response,
    url: String,
}

impl DownloadResponse {
    pub(crate) fn new(response: reqwest::Response, url: String) -> Self {
        Self { response, url }
    }

    pub async fn chunk(&mut self) -> Result<Option<Bytes>, ComfyError> {
        self.response
            .chunk()
            .await
            .map_err(|err| ComfyError::Transport {
                url: self.url.clone(),
                detail: error_chain(&err),
            })
    }
}
