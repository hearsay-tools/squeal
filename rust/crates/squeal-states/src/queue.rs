//! What a running daemon has queued. A native daemon keeps its queue in memory and writes it to
//! the store when it stops, so while it runs only its own answer tells a queued file from one
//! nothing will run (032-575).

use std::collections::HashMap;

use squeal_json::{Object, Value};

use crate::model::{KeyRow, Phase, Validity};
use crate::states::{WorktreeStates, class_of};

/// The mark of a line or standing that must not say its files are not queued.
pub(crate) const QUEUE_UNKNOWN: &str = "queueUnknown";

/// Where the queue of one read comes from.
#[derive(Debug, Clone, Default)]
pub enum Queue {
    /// The stored rows tell it: no daemon runs, or one that writes it there.
    #[default]
    Stored,
    /// A daemon runs and did not tell it. The rows prove no file unqueued.
    Untold,
    Told(Told),
}

/// A daemon's own answer, by key. A test file's key names the file too.
#[derive(Debug, Clone)]
pub struct Told {
    revision: i64,
    /// Whether every queued file is in it. If not, a file it leaves out may still be queued.
    whole: bool,
    phases: HashMap<String, Phase>,
}

impl Queue {
    /// The `queue` of a daemon's plain checkpoint answer.
    pub fn of(reply: &Value) -> Self {
        Self::told(reply).map_or(Self::Untold, Self::Told)
    }

    fn told(reply: &Value) -> Option<Told> {
        let queue = reply.get("queue")?;
        let mut phases = HashMap::new();
        for (name, phase) in [("queued", Phase::Queued), ("running", Phase::Running)] {
            for key in queue[name].as_array()? {
                phases.insert(key.as_str()?.to_owned(), phase);
            }
        }
        Some(Told {
            revision: reply["revision"].as_i64()?,
            whole: queue["whole"].as_bool()?,
            phases,
        })
    }

    /// Take back the mark of a slow or group line: the queue is known after all.
    pub fn told_line(line: &mut Value) {
        if let Value::Object(fields) = line {
            let mut told = Object::new();
            for (name, value) in fields.iter().filter(|(name, _)| *name != QUEUE_UNKNOWN) {
                told.insert(name.clone(), value.clone());
            }
            *fields = told;
        }
    }

    /// Whether a file with no phase here is surely not queued at `revision`.
    pub(crate) fn known(&self, revision: i64) -> bool {
        match self {
            Self::Stored => true,
            Self::Untold => false,
            Self::Told(t) => t.whole && t.revision == revision,
        }
    }

    /// Mark the rows it holds, as the store shows them after the daemon stops. A stored phase
    /// stands, and so does a result: a run may have ended since the answer.
    pub(crate) fn mark(&self, states: &mut WorktreeStates, keys: &mut [KeyRow]) {
        let Self::Told(told) = self else { return };
        let mut unfinished = HashMap::new();
        for row in keys.iter_mut() {
            let id = row.test_file.id();
            if row.pending.is_none() {
                let phase = row.key.as_ref().and_then(|key| told.phases.get(key));
                let own = states.file(&id).map(|f| &f.checks);
                if phase.is_none() || class_of(Some(row), own) == Validity::Current {
                    continue;
                }
                row.pending = phase.copied();
            }
            unfinished.extend(row.pending.map(|phase| (id, phase)));
        }
        states.queue(&unfinished);
    }
}

#[test]
fn only_a_whole_answer_at_this_revision_proves_a_file_unqueued() {
    use squeal_json::{array, object};
    let reply = |queue: Value| object! {"revision" => 7, "queue" => queue};
    let queue = |whole: bool| {
        let queue = object! {"whole" => whole, "queued" => array!["k"], "running" => array![]};
        Queue::of(&reply(queue))
    };
    assert!(Queue::Stored.known(7));
    assert!(queue(true).known(7));
    assert!(!queue(true).known(8));
    assert!(!queue(false).known(7));
    // Too large to send, or a daemon that sent none.
    assert!(!Queue::of(&reply(Value::Null)).known(7));
    assert!(!Queue::of(&object! {"revision" => 7}).known(7));
}
