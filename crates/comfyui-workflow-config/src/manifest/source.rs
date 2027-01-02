use std::collections::BTreeMap;
use std::ops::Range;
use std::path::Path;

use toml::Spanned;

use crate::error::LoadError;

pub(super) struct Source<'a> {
    pub(super) path: &'a Path,
    starts: Vec<usize>,
}

impl<'a> Source<'a> {
    pub(super) fn new(text: &'a str, path: &'a Path) -> Self {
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
