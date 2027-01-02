use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;
use serde_json::Value as Json;
use toml::Spanned;

use super::Manifest;
use super::hooks::validate_hook_targets;
use super::param::parse_param;
use super::source::{Source, SourceLines};
use crate::error::LoadError;

impl Manifest {
    pub(crate) fn parse(text: &str, path: &Path) -> Result<Self, LoadError> {
        let src = Source::new(text, path);
        let raw: RawManifest = toml::from_str(text).map_err(|err| match err.span() {
            Some(span) => src.at(span, err.message()),
            None => LoadError::new(LoadError::at_file(path), err.message()),
        })?;

        if raw.description.get_ref().trim().is_empty() {
            return Err(src.at(raw.description.span(), "description must not be empty"));
        }

        let mut params = BTreeMap::new();
        let mut lines = SourceLines::default();
        for (name, raw_param) in &raw.params {
            let (param, param_lines) = parse_param(&src, name, raw_param)?;
            params.insert(name.clone(), param);
            lines.params.insert(name.clone(), param_lines);
        }

        validate_hook_targets(&params, &lines, src.path)?;

        Ok(Self {
            description: raw.description.get_ref().clone(),
            params,
            lines,
        })
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawManifest {
    description: Spanned<String>,
    #[serde(default)]
    params: BTreeMap<String, Spanned<RawParam>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawParam {
    pub(super) target: Spanned<Vec<Spanned<String>>>,
    #[serde(rename = "type")]
    pub(super) ty: Spanned<String>,
    #[serde(default)]
    pub(super) default: Option<Spanned<Json>>,
    #[serde(default)]
    pub(super) range: Option<Spanned<Vec<Spanned<Json>>>>,
    #[serde(default, rename = "enum")]
    pub(super) values: Option<Spanned<Vec<Spanned<Json>>>>,
    #[serde(default)]
    pub(super) description: Option<Spanned<String>>,
    #[serde(default)]
    pub(super) hook: Vec<Spanned<RawHook>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawHook {
    pub(super) when: Spanned<String>,
    #[serde(default)]
    pub(super) remove: Vec<Spanned<Vec<Spanned<String>>>>,
    #[serde(default)]
    pub(super) set: Vec<Spanned<RawHookSet>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawHookSet {
    pub(super) target: Spanned<Vec<Spanned<String>>>,
    pub(super) value: Spanned<Json>,
}
