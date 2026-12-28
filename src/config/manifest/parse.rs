use std::collections::BTreeMap;
use std::ops::Range;
use std::path::Path;

use serde::Deserialize;
use serde_json::Value as Json;
use toml::Spanned;

use super::Manifest;
use super::hooks::validate_hook_targets;
use super::param::parse_param;
use crate::config::error::LoadError;

impl Manifest {
    pub(in crate::config) fn parse(text: &str, path: &Path) -> Result<Self, LoadError> {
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

pub(super) struct Source<'a> {
    path: &'a Path,
    starts: Vec<usize>,
}

impl<'a> Source<'a> {
    fn new(text: &'a str, path: &'a Path) -> Self {
        let mut starts = vec![0];
        starts.extend(
            text.bytes()
                .enumerate()
                .filter(|(_, b)| *b == b'\n')
                .map(|(i, _)| i + 1),
        );
        Self { path, starts }
    }

    pub(super) fn line(&self, offset: usize) -> usize {
        match self.starts.binary_search(&offset) {
            Ok(i) => i + 1,
            Err(i) => i,
        }
    }

    pub(super) fn at(
        &self,
        span: impl Into<Range<usize>>,
        message: impl Into<String>,
    ) -> LoadError {
        let span = span.into();
        LoadError::new(
            LoadError::at_line(self.path, self.line(span.start)),
            message,
        )
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct SourceLines {
    pub(super) params: BTreeMap<String, ParamLines>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct ParamLines {
    pub(super) target: usize,
    pub(super) ty: usize,
    pub(super) hooks: Vec<HookLines>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct HookLines {
    pub(super) remove: Vec<usize>,
    pub(super) set: Vec<usize>,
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

pub(super) fn path_segments(
    src: &Source<'_>,
    name: &str,
    field: &str,
    segments: &Spanned<Vec<Spanned<String>>>,
) -> Result<Vec<String>, LoadError> {
    if segments.get_ref().is_empty() {
        return Err(src.at(
            segments.span(),
            format!("params.{name}.{field} must not be empty"),
        ));
    }
    let mut out = Vec::with_capacity(segments.get_ref().len());
    for segment in segments.get_ref() {
        if segment.get_ref().is_empty() {
            return Err(src.at(
                segment.span(),
                format!("params.{name}.{field} contains an empty path segment"),
            ));
        }
        out.push(segment.get_ref().clone());
    }
    Ok(out)
}
