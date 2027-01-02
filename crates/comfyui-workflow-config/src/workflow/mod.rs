//! The workflow set is one directory per host, rescanned on every call:
//! a server may live for a whole session, so a workflow added minutes ago must work without a restart.
//! A name is a file name, and a directory whose name is not a host in `env.toml` is reported, not ignored.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value as Json;

use crate::error::LoadError;

use super::Host;
use super::manifest::Manifest;
use loader::{load_workflow, report_layout_errors, workflow_pairs};

mod loader;
mod report;

pub use report::report_broken;

/// A workflow is `<name>.json` plus `<name>.toml`:
/// the JSON is the API prompt submitted as-is, the TOML is the parameter contract.
#[derive(Debug, Clone)]
pub struct Workflow {
    pub host: String,
    pub name: String,
    pub description: String,
    pub manifest: Manifest,
    pub json: Json,
}

#[derive(Debug, Clone, Default)]
pub struct Workflows {
    hosts: Vec<Host>,
    workflows: Vec<Workflow>,
    by_key: BTreeMap<String, BTreeMap<String, usize>>,
    broken: Vec<LoadError>,
}

impl Workflows {
    pub fn hosts(&self) -> &[Host] {
        &self.hosts
    }

    pub fn host(&self, name: &str) -> Option<&Host> {
        self.hosts.iter().find(|host| host.name == name)
    }

    pub fn workflows_for_host<'a>(&'a self, host: &'a str) -> impl Iterator<Item = &'a Workflow> {
        self.workflows
            .iter()
            .filter(move |workflow| workflow.host == host)
    }

    /// Exact lookup on both names:
    /// the model repeats what it was shown,
    /// so a fuzzy match would quietly run a different workflow,
    /// or the same workflow on the wrong host.
    pub fn get(&self, host: &str, name: &str) -> Option<&Workflow> {
        self.by_key
            .get(host)
            .and_then(|workflows| workflows.get(name))
            .map(|index| &self.workflows[*index])
    }

    pub fn workflow_names(&self, host: &str) -> Vec<String> {
        self.workflows_for_host(host)
            .map(|workflow| workflow.name.clone())
            .collect()
    }

    pub fn count(&self) -> usize {
        self.workflows.len()
    }

    /// The pairs that failed to load: one author's typo must not take the server down.
    pub(crate) fn broken(&self) -> &[LoadError] {
        &self.broken
    }
}

pub(super) fn load(dir: &Path, hosts: &[Host]) -> Workflows {
    let mut workflows = Workflows {
        hosts: hosts.to_vec(),
        ..Workflows::default()
    };

    if let Err(error) = report_layout_errors(dir, hosts, &mut workflows.broken) {
        workflows.broken.push(error);
        return workflows;
    }

    let order: BTreeMap<&str, usize> = hosts
        .iter()
        .enumerate()
        .map(|(index, host)| (host.name.as_str(), index))
        .collect();

    for host in hosts {
        let (jsons, errors) = workflow_pairs(&dir.join(&host.name));
        workflows.broken.extend(errors);
        for json in jsons {
            match load_workflow(&json, &host.name) {
                Ok(workflow) => workflows.workflows.push(workflow),
                Err(mut errs) => workflows.broken.append(&mut errs),
            }
        }
    }

    workflows.workflows.sort_by(|a, b| {
        order
            .get(a.host.as_str())
            .cmp(&order.get(b.host.as_str()))
            .then_with(|| a.name.as_bytes().cmp(b.name.as_bytes()))
    });
    for (index, workflow) in workflows.workflows.iter().enumerate() {
        workflows
            .by_key
            .entry(workflow.host.clone())
            .or_default()
            .insert(workflow.name.clone(), index);
    }
    workflows
}

#[cfg(test)]
mod tests;
