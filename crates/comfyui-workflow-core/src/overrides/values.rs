use serde_json::{Map, Number, Value as Json};

use super::FileSlot;
use super::random::sample;
use crate::error::ParamError;
use comfyui_workflow_config::{Manifest, Param, ParamType, is_integer, is_leaf_scalar, json_kind};

pub(super) fn apply_values(
    manifest: &Manifest,
    out: &mut Json,
    files: &mut Vec<FileSlot>,
    params: &Map<String, Json>,
    rng: &mut dyn FnMut() -> u64,
    errors: &mut Vec<ParamError>,
) {
    for (name, param) in &manifest.params {
        match params.get(name) {
            Some(value) => {
                // An explicit value always beats a random draw, `0` included.
                if !param.ty.accepts(value) {
                    errors.push(ParamError::TypeMismatch {
                        param: name.clone(),
                        expected: param.ty.as_str(),
                        got: json_kind(value),
                    });
                    continue;
                }
                if param.ty == ParamType::File {
                    files.push(FileSlot {
                        pointer: param.pointer(),
                        path: value.as_str().unwrap_or_default().to_string(),
                    });
                    continue;
                }
                let value = coerce(param.ty, value);
                if let Err(err) = check_range(name, param, &value) {
                    errors.push(err);
                    continue;
                }
                if let Err(err) = check_enum(name, param, &value) {
                    errors.push(err);
                    continue;
                }
                if let Err(err) = write(out, name, param, value) {
                    errors.push(err);
                }
            }
            None if param.random => {
                // The draw stays inside the declared range or enum:
                // it must be a value the workflow accepts.
                match sample(name, param, rng) {
                    Ok(value) => {
                        if let Err(err) = write(out, name, param, value) {
                            errors.push(err);
                        }
                    }
                    Err(err) => errors.push(err),
                }
            }
            None => {
                // The default is applied like any other value,
                // hooks run afterwards and may delete or overwrite what it wrote.
                // An empty file path means "no file".
                if let Some(default) = &param.default {
                    if param.ty == ParamType::File {
                        let path = default.as_str().unwrap_or_default();
                        if !path.is_empty() {
                            files.push(FileSlot {
                                pointer: param.pointer(),
                                path: path.to_string(),
                            });
                        }
                    } else if let Err(err) = write(out, name, param, default.clone()) {
                        errors.push(err);
                    }
                }
            }
        }
    }
}

fn coerce(ty: ParamType, value: &Json) -> Json {
    match ty {
        ParamType::Float if is_integer(value) => number(value.as_f64().unwrap_or(0.0)),
        _ => value.clone(),
    }
}

// `serde_json` cannot hold infinity or NaN,
// so a non-finite float becomes `0`:
// one bad number must not sink the whole submit.
pub(super) fn number(value: f64) -> Json {
    Json::Number(Number::from_f64(value).unwrap_or_else(|| Number::from(0i64)))
}

fn check_range(name: &str, param: &Param, value: &Json) -> Result<(), ParamError> {
    let Some((min, max)) = param.range else {
        return Ok(());
    };
    let got = value.as_f64().unwrap_or(f64::NAN);
    if got >= min && got <= max {
        Ok(())
    } else {
        Err(ParamError::OutOfRange {
            param: name.to_string(),
            min,
            max,
            got,
        })
    }
}

fn check_enum(name: &str, param: &Param, value: &Json) -> Result<(), ParamError> {
    let Some(values) = &param.values else {
        return Ok(());
    };
    let got = value.as_str().unwrap_or_default();
    if values.iter().any(|v| v == got) {
        Ok(())
    } else {
        Err(ParamError::NotInEnum {
            param: name.to_string(),
            allowed: values.clone(),
            got: got.to_string(),
        })
    }
}

fn write(out: &mut Json, name: &str, param: &Param, value: Json) -> Result<(), ParamError> {
    let pointer = param.pointer();
    let target = out
        .pointer_mut(&pointer)
        .ok_or_else(|| ParamError::BadTarget {
            param: name.to_string(),
            pointer: pointer.clone(),
        })?;
    // A ComfyUI link is an array, not a value: writing into one would corrupt the graph.
    if !is_leaf_scalar(target) {
        return Err(ParamError::BadTarget {
            param: name.to_string(),
            pointer,
        });
    }
    *target = value;
    Ok(())
}
