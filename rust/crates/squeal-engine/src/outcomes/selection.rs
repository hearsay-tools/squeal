use super::{PathId, TestFileRef, Value};

pub struct Selection {
    pub(super) file: TestFileRef,
    pub(super) key: String,
    pub(super) inputs: Vec<PathId>,
    pub(super) remote: Option<String>,
}

impl Selection {
    /// All regular and absent file inputs of the key, including the test.
    pub fn new(file: TestFileRef, key: impl Into<String>, inputs: Vec<PathId>) -> Self {
        Self {
            file,
            key: key.into(),
            inputs,
            remote: None,
        }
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
}

impl Current {
    pub fn local(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            remote: None,
        }
    }

    /// Only after independent proof of the executed tree, runtime and declared
    /// inputs on this machine. A host's `remote` field is NOT such proof.
    pub fn verified_remote(key: impl Into<String>, machine: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            remote: Some(machine.into()),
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
