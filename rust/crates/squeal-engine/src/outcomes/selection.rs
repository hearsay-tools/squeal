use super::{Ledger, PathId, TestFileRef, Value};

/// Supplied only by the key index, never by a runner report. None names root.
#[derive(Default)]
pub(super) struct Listings {
    epoch: u64,
    reads: Vec<(Option<PathId>, String)>,
}

impl Listings {
    pub(super) fn covers(&self, now: &Self, ledger: &Ledger, start: u64, read: &Value) -> bool {
        if self.epoch != start || now.epoch <= start || now.epoch != ledger.epoch() {
            return false;
        }
        let dir = match read.as_str() {
            Some("") => None,
            Some(name) => match ledger.paths().lookup(name.as_bytes()) {
                Some(id) => Some(id),
                None => return false,
            },
            None => return false,
        };
        self.reads
            .iter()
            .any(|entry| entry.0 == dir && now.reads.contains(entry))
    }
}

pub struct Selection {
    pub(super) file: TestFileRef,
    pub(super) key: String,
    pub(super) inputs: Vec<PathId>,
    pub(super) remote: Option<String>,
    pub(super) listings: Listings,
}

impl Selection {
    /// All regular and absent file inputs of the key, including the test.
    pub fn new(file: TestFileRef, key: impl Into<String>, inputs: Vec<PathId>) -> Self {
        Self {
            file,
            key: key.into(),
            inputs,
            remote: None,
            listings: Listings::default(),
        }
    }

    pub(crate) fn with_listings(mut self, epoch: u64, reads: &[(Option<PathId>, String)]) -> Self {
        self.listings = Listings {
            epoch,
            reads: reads.to_vec(),
        };
        self
    }

    pub fn on_remote(mut self, machine: impl Into<String>) -> Self {
        self.remote = Some(machine.into());
        self
    }
}

/// The independently revalidated key. None at the call site means no proof.
pub struct Current {
    pub(super) key: String,
    pub(super) remote: Option<String>,
    pub(super) listings: Listings,
}

impl Current {
    pub fn local(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            remote: None,
            listings: Listings::default(),
        }
    }

    pub(crate) fn with_listings(mut self, epoch: u64, reads: &[(Option<PathId>, String)]) -> Self {
        self.listings = Listings {
            epoch,
            reads: reads.to_vec(),
        };
        self
    }

    /// Only after independent proof of the executed tree, runtime and declared
    /// inputs on this machine. A host's `remote` field is NOT such proof.
    pub fn verified_remote(key: impl Into<String>, machine: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            remote: Some(machine.into()),
            listings: Listings::default(),
        }
    }
}

#[derive(Clone, Copy)]
pub enum Completion<'a> {
    Report(&'a Value),
    Cancelled(Option<&'a Value>),
    TimedOut(Option<&'a Value>),
    Lost,
    NotStarted,
}
