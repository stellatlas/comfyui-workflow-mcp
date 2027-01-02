use serde_json::Value as Json;

use crate::error::{ComfyError, Stage, preview_body};
use crate::models::{RemoteFile, RemoteKind};

pub(crate) fn parse_body(stage: Stage, status: u16, body: &str) -> Result<Json, ComfyError> {
    serde_json::from_str(body).map_err(|_| ComfyError::HttpStatus {
        stage,
        status,
        body: preview_body(body),
    })
}

// Non-200 handling: a JSON body is forwarded verbatim,
// anything else is cut to 500 bytes so that a proxy's HTML page never becomes the model's context.
pub(crate) fn json_error(stage: Stage, status: u16, body: &str) -> ComfyError {
    match parse_body(stage, status, body) {
        Ok(value) => ComfyError::Raw {
            stage,
            detail: pretty(&value),
        },
        Err(err) => err,
    }
}

pub(crate) fn pretty(value: &Json) -> String {
    serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string())
}

/// `outputs` mixes images, dims and text,
/// only objects with a `filename` are downloadable,
/// and `type=output` wins over `temp` so no image is fetched twice.
pub fn collect_files(outputs: &Json) -> Vec<RemoteFile> {
    let mut found = Vec::new();

    let Some(nodes) = outputs.as_object() else {
        return found;
    };
    for value in nodes.values() {
        match value {
            Json::Array(items) => collect_array(items, &mut found),
            Json::Object(inner) => {
                for array in inner.values().filter_map(Json::as_array) {
                    collect_array(array, &mut found);
                }
            }
            _ => {}
        }
    }

    if found.iter().any(|file| file.kind == RemoteKind::Output) {
        found.retain(|file| file.kind == RemoteKind::Output);
    }
    found
}

fn collect_array(items: &[Json], found: &mut Vec<RemoteFile>) {
    for item in items {
        let Some(object) = item.as_object() else {
            continue;
        };
        let Some(filename) = object.get("filename").and_then(Json::as_str) else {
            continue;
        };
        let subfolder = object
            .get("subfolder")
            .and_then(Json::as_str)
            .unwrap_or_default()
            .to_string();
        let kind = match object.get("type").and_then(Json::as_str) {
            Some("temp") => RemoteKind::Temp,
            _ => RemoteKind::Output,
        };
        found.push(RemoteFile {
            filename: filename.to_string(),
            subfolder,
            kind,
        });
    }
}

// reqwest's own Display is only "builder error" or "error sending request",
// the actionable detail (missing root certificates, connection refused, DNS) is in the chain.
pub(crate) fn error_chain(err: &(dyn std::error::Error + 'static)) -> String {
    let mut out = err.to_string();
    let mut cur = err.source();
    while let Some(cause) = cur {
        out.push_str(": ");
        out.push_str(&cause.to_string());
        cur = cause.source();
    }
    out
}

#[cfg(test)]
mod tests {
    use serde_json::Value as Json;

    use super::*;
    use crate::models::{RemoteFile, RemoteKind};

    #[test]
    fn collect_files_skips_non_file_entries() {
        let outputs = serde_json::json!({
            "9": {"images": [
                {"filename": "a.png", "subfolder": "", "type": "output",
                 "metadata": {"kind": "image"}}
            ]},
            "34": {"dims": [512, 512]},
            "26": {"text": ["some text"]},
            "18:13": {"last_incoming": {"__value__": 1}},
            "5": "not-an-object"
        });
        let files = collect_files(&outputs);
        assert_eq!(
            files,
            vec![RemoteFile {
                filename: "a.png".to_string(),
                subfolder: String::new(),
                kind: RemoteKind::Output,
            }]
        );

        // A shape nobody expects must not panic, it must only yield nothing.
        assert!(collect_files(&serde_json::json!({})).is_empty());
        assert!(collect_files(&serde_json::json!([1, 2, 3])).is_empty());
        assert!(collect_files(&Json::Null).is_empty());
    }

    #[test]
    fn collect_files_prefers_output_over_temp() {
        let outputs = serde_json::json!({
            "1": {"images": [{"filename": "final.png", "type": "output"}]},
            "2": {"images": [{"filename": "preview.png", "type": "temp", "subfolder": "x"}]}
        });
        let files = collect_files(&outputs);
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].filename, "final.png");
    }

    #[test]
    fn collect_files_falls_back_to_temp() {
        let outputs = serde_json::json!({
            "36": {"images": [{"filename": "ui.png", "type": "temp"}]},
            "26": {"text": ["layout json"]}
        });
        let files = collect_files(&outputs);
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].kind, RemoteKind::Temp);
        assert_eq!(files[0].subfolder, "");
    }
}
