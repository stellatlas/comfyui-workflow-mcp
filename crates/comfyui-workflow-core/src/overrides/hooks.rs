use serde_json::{Map, Value as Json};

use crate::error::ParamError;
use comfyui_workflow_config::{HookWhen, Manifest, pointer};

pub(super) fn apply_hooks(
    manifest: &Manifest,
    out: &mut Json,
    params: &Map<String, Json>,
) -> Result<(), ParamError> {
    for (name, param) in &manifest.params {
        if params.contains_key(name) {
            continue;
        }
        for hook in &param.hooks {
            match hook.when {
                HookWhen::Default => {}
            }
            for path in &hook.remove {
                if !remove_at(out, path) {
                    return Err(ParamError::BadTarget {
                        param: name.clone(),
                        pointer: pointer(path),
                    });
                }
            }
            for entry in &hook.set {
                match out.pointer_mut(&pointer(&entry.target)) {
                    Some(slot) => *slot = entry.value.clone(),
                    None => {
                        return Err(ParamError::BadTarget {
                            param: name.clone(),
                            pointer: pointer(&entry.target),
                        });
                    }
                }
            }
        }
    }
    Ok(())
}

// Deleting the key is how a link is disconnected in the API JSON.
// There is no "set it to nothing":
// TOML cannot even spell null, and ComfyUI would still read the key as a value.
fn remove_at(json: &mut Json, path: &[String]) -> bool {
    let Some((last, parents)) = path.split_last() else {
        return false;
    };
    let mut cursor = json;
    for segment in parents {
        match cursor.get_mut(segment) {
            Some(next) => cursor = next,
            None => return false,
        }
    }
    match cursor {
        Json::Object(map) => map.remove(last).is_some(),
        _ => false,
    }
}
