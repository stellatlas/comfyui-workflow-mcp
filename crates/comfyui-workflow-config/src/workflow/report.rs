use std::collections::BTreeSet;
use std::sync::{Mutex, OnceLock};

use tracing::warn;

use crate::error::LoadError;

use super::Workflows;

// A broken workflow is left out of the set and the others keep working:
// one author's typo must not take down the server.
// Reloads report only newly broken workflows,
// so a lasting typo does not fill the log on every call.
pub fn report_broken(workflows: &Workflows) {
    static REPORTED: OnceLock<Mutex<BrokenLog>> = OnceLock::new();
    let mut reported = REPORTED
        .get_or_init(|| Mutex::new(BrokenLog::default()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    for error in reported.unseen(workflows.broken()) {
        warn!("workflow skipped: {error}");
    }
}

#[derive(Default)]
pub(super) struct BrokenLog {
    reported: BTreeSet<String>,
}

impl BrokenLog {
    pub(super) fn unseen<'a>(&mut self, errors: &'a [LoadError]) -> Vec<&'a LoadError> {
        let mut current = BTreeSet::new();
        let mut unseen = Vec::new();
        for error in errors {
            let text = error.to_string();
            if !current.insert(text.clone()) {
                continue;
            }
            if !self.reported.contains(&text) {
                unseen.push(error);
            }
        }
        self.reported = current;
        unseen
    }
}
