//! Parameters are applied to a copy of the workflow by exact JSON pointer,
//! never by class_type and title:
//! default titles repeat,
//! so a semantic match can write the positive prompt into the negative one.

use serde_json::{Map, Value as Json};

use crate::error::ParamError;
use comfyui_workflow_config::Manifest;

mod hooks;
mod random;
mod values;

use hooks::apply_hooks;
pub(crate) use random::os_rng;
use values::apply_values;

/// A file parameter whose value is still a local path:
/// the name on ComfyUI's side only exists after the file is hashed and uploaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FileSlot {
    pub(crate) pointer: String,
    pub(crate) path: String,
}

#[derive(Debug, Clone)]
pub(crate) struct Resolved {
    pub(crate) json: Json,
    pub(crate) files: Vec<FileSlot>,
}

/// Writes the names the server returned into the JSON.
/// A pointer that no longer resolves means the file changed after it was loaded:
/// rejecting the run is better than submitting a prompt that still holds a local path.
pub(crate) fn apply_files(json: &mut Json, named: &[(String, String)]) -> Result<(), String> {
    for (pointer, name) in named {
        match json.pointer_mut(pointer) {
            Some(slot) => *slot = Json::String(name.clone()),
            None => return Err(pointer.clone()),
        }
    }
    Ok(())
}

/// Two behaviours only:
/// a `default` makes a parameter optional, no `default` makes it required.
/// A third one (keep whatever the JSON holds),
/// would make the result depend on whether the caller happened to pass a value.
pub(crate) fn resolve(
    manifest: &Manifest,
    json: &Json,
    params: Option<&Map<String, Json>>,
    rng: &mut dyn FnMut() -> u64,
) -> Result<Resolved, ParamError> {
    let empty = Map::new();
    let params = params.unwrap_or(&empty);
    // Collect every caller-fixable error before hooks can mutate the prompt,
    // so one retry can fix all arguments.
    let mut errors = validate_request(manifest, params);

    let mut out = json.clone();
    let mut files = Vec::new();
    apply_values(manifest, &mut out, &mut files, params, rng, &mut errors);
    if !errors.is_empty() {
        return Err(collapse(errors));
    }
    apply_hooks(manifest, &mut out, params)?;
    Ok(Resolved { json: out, files })
}

fn collapse(mut errors: Vec<ParamError>) -> ParamError {
    if errors.len() == 1 {
        errors.pop().expect("one error")
    } else {
        ParamError::Multiple(errors)
    }
}

fn validate_request(manifest: &Manifest, params: &Map<String, Json>) -> Vec<ParamError> {
    let mut errors = Vec::new();
    let mut unknown: Vec<String> = params
        .keys()
        .filter(|key| !manifest.params.contains_key(*key))
        .cloned()
        .collect();
    if !unknown.is_empty() {
        unknown.sort();
        errors.push(ParamError::Unknown {
            unknown,
            allowed: manifest.params.keys().cloned().collect(),
        });
    }

    let missing: Vec<(String, Option<String>)> = manifest
        .params
        .iter()
        .filter(|(name, param)| param.required() && !params.contains_key(*name))
        .map(|(name, param)| (name.clone(), param.description.clone()))
        .collect();
    if !missing.is_empty() {
        errors.push(ParamError::Missing { items: missing });
    }
    errors
}

#[cfg(test)]
mod tests;
