use std::path::Path;

use serde_json::Value as Json;

use super::*;
use crate::error::LoadError;

impl Manifest {
    /// Every problem is collected so one round reports them all,
    /// and each error points at the field that needs editing.
    pub(crate) fn validate(&self, json: &Json, path: &Path) -> Result<(), Vec<LoadError>> {
        let mut errors = Vec::new();

        for (name, param) in &self.params {
            let lines = self
                .lines
                .params
                .get(name)
                .expect("parsed parameters carry their source lines");
            let pointer = param.pointer();
            let Some(value) = json.pointer(&pointer) else {
                errors.push(LoadError::new(
                    LoadError::at_line(path, lines.target),
                    format!("params.{name}.target={pointer} does not exist in the workflow JSON"),
                ));
                continue;
            };

            if !is_leaf_scalar(value) {
                let what = match value {
                    Json::Array(_) => "an array (a link, not a parameter)",
                    Json::Object(_) => "an object",
                    Json::Null => "null",
                    _ => unreachable!("is_leaf_scalar excludes number/string/bool"),
                };
                errors.push(LoadError::new(
                    LoadError::at_line(path, lines.target),
                    format!("params.{name}.target={pointer} points to {what}; it must point to a leaf scalar"),
                ));
                continue;
            }

            if !param.ty.accepts(value) {
                errors.push(LoadError::new(
                    LoadError::at_line(path, lines.ty),
                    format!(
                        "params.{name}.type = {} but {pointer} is {} in the workflow JSON; they are incompatible",
                        param.ty.as_str(),
                        json_kind(value)
                    ),
                ));
            }
        }

        for (name, param) in &self.params {
            let lines = self
                .lines
                .params
                .get(name)
                .expect("parsed parameters carry their source lines");
            for (hook, hook_lines) in param.hooks.iter().zip(&lines.hooks) {
                let paths = hook
                    .remove
                    .iter()
                    .zip(&hook_lines.remove)
                    .chain(hook.set.iter().map(|s| &s.target).zip(&hook_lines.set));
                for (declared, &line) in paths {
                    let pointer = pointer(declared);
                    if json.pointer(&pointer).is_none() {
                        errors.push(LoadError::new(
                            LoadError::at_line(path, line),
                            format!(
                                "params.{name}.hook target={pointer} does not exist in the workflow JSON"
                            ),
                        ));
                    }
                }
            }
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}
