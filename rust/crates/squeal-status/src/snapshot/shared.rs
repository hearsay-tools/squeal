//! `sharedOf` (018 D19). Only the successful snapshot attempt can request a probe.

use std::io;
use std::path::{Path, PathBuf};

use squeal_json::{Object, Value, object};
use squeal_worktree::PinnedNode;

use super::splice;
use crate::Request;

pub(crate) struct Pending {
    pub(super) fields: Object,
    pub(super) shared: Option<Shared>,
}

pub(super) struct Shared {
    reference: Value,
    node: Option<Mismatch>,
    squeal: Object,
}

struct Mismatch {
    root: PathBuf,
    needed: Value,
    daemon: Value,
    test_files: Value,
    imports: i64,
}

impl Shared {
    pub(super) fn new(reference: &Value, root: &Path, imports: &[Value], squeal: Object) -> Self {
        let node = imports.first().and_then(|first| {
            let node = first.get("node")?;
            let only = imports
                .iter()
                .filter(|i| i["node"]["only"].as_bool() == Some(true))
                .count();
            Some(Mismatch {
                root: root.into(),
                needed: node["exported"].clone(),
                daemon: node["here"].clone(),
                test_files: first["notCurrent"]["environment"].clone(),
                imports: i64::try_from(only).expect("import count fits i64"),
            })
        });
        Self {
            reference: reference.clone(),
            node,
            squeal,
        }
    }
}

impl Pending {
    pub(crate) fn finish(mut self, request: &Request<'_>) -> io::Result<Object> {
        if let Some(shared) = self.shared {
            let mut out = Object::new();
            out.insert("ref", shared.reference);
            if let Some(m) = shared.node {
                let pin = (request.pinned_node)(&m.root)?;
                out.insert(
                    "node",
                    object! {
                        "needed" => m.needed,
                        "daemon" => m.daemon,
                        "pin" => pin_of(pin),
                        "testFiles" => m.test_files,
                        "imports" => m.imports,
                    },
                );
            }
            splice(&mut out, shared.squeal);
            self.fields.insert("shared", out);
        }
        Ok(self.fields)
    }
}

fn pin_of(pin: PinnedNode) -> Object {
    let (state, wanted) = match pin {
        PinnedNode::Pinned { version, .. } => ("pinned", Some(version)),
        PinnedNode::Unpinned { reason, wanted } => (reason.as_str(), wanted),
    };
    let mut out = Object::new();
    out.insert("state", state);
    if let Some(wanted) = wanted {
        out.insert("wanted", wanted);
    }
    out
}
