use serde_json::Value as Json;

use super::values::number;

use crate::error::ParamError;
use comfyui_workflow_config::{Param, ParamType};

pub(super) fn sample(
    name: &str,
    param: &Param,
    rng: &mut dyn FnMut() -> u64,
) -> Result<Json, ParamError> {
    match param.ty {
        ParamType::Integer => {
            // The range is part of the contract, so it is required:
            // a random parameter without one never reaches a run.
            let Some((min, max)) = param.range else {
                return Err(ParamError::TypeMismatch {
                    param: name.to_string(),
                    expected: "integer with range",
                    got: "integer without range",
                });
            };
            let lo = min.ceil() as i64;
            let hi = max.floor() as i64;
            let span = (hi as i128 - lo as i128 + 1).max(1) as u128;
            let offset = (rng() as u128) % span;
            let value = lo as i128 + offset as i128;
            i64::try_from(value)
                .map(Json::from)
                .map_err(|_| ParamError::OutOfRange {
                    param: name.to_string(),
                    min,
                    max,
                    got: value as f64,
                })
        }
        ParamType::Float => {
            let Some((min, max)) = param.range else {
                return Err(ParamError::TypeMismatch {
                    param: name.to_string(),
                    expected: "float with range",
                    got: "float without range",
                });
            };
            // The draw must fit the 53-bit mantissa of an f64; the extra low bits are dropped.
            let unit = (rng() >> 11) as f64 / (1u64 << 53) as f64;
            let value = min + unit * (max - min);
            Ok(number(value))
        }
        ParamType::String => {
            let values = param
                .values
                .as_ref()
                .filter(|values| !values.is_empty())
                .ok_or_else(|| ParamError::TypeMismatch {
                    param: name.to_string(),
                    expected: "string with enum",
                    got: "string without enum",
                })?;
            let index = (rng() as usize) % values.len();
            Ok(Json::from(values[index].clone()))
        }
        // Rejected at load time; this arm only exists so the function cannot panic.
        ParamType::Boolean | ParamType::File => Err(ParamError::TypeMismatch {
            param: name.to_string(),
            expected: "integer / float / string",
            got: param.ty.as_str(),
        }),
    }
}

/// The bytes come from `/dev/urandom`,
/// if it cannot be opened the clock is used instead,
/// because degraded randomness beats failing the whole run.
pub(crate) fn os_rng() -> impl FnMut() -> u64 {
    use std::io::Read;

    move || {
        let mut buf = [0u8; 8];
        match std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut buf)) {
            Ok(()) => u64::from_le_bytes(buf),
            Err(_) => std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(1),
        }
    }
}
