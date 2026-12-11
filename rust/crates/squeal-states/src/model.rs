//! The records the states sections read, as TypeScript's repositories decode them
//! (`src/core/types/state.ts`, `src/core/types/store-records.ts`), and their JSON.

use squeal_json::{Object, Value};

/// A test file: its project and path (`TestFileRef`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TestFileRef {
    pub project: String,
    pub path: String,
}

impl TestFileRef {
    pub fn new(project: impl Into<String>, path: impl Into<String>) -> Self {
        Self {
            project: project.into(),
            path: path.into(),
        }
    }

    /// `testFileId`: project and path joined by a NUL.
    pub fn id(&self) -> String {
        format!("{}\0{}", self.project, self.path)
    }

    pub fn json(&self) -> Value {
        squeal_json::object! { "project" => self.project.as_str(), "path" => self.path.as_str() }
    }

    /// A `{ project, path }` object; `None` when either is not a string.
    pub fn from_json(value: &Value) -> Option<Self> {
        Some(Self::new(
            value.get("project")?.as_str()?,
            value.get("path")?.as_str()?,
        ))
    }
}

/// A known state's validity (`Validity`), in the order TypeScript's counts list them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Validity {
    Current,
    Pending,
    Stale,
    Unknown,
}

impl Validity {
    pub const ALL: [Validity; 4] = [
        Validity::Current,
        Validity::Pending,
        Validity::Stale,
        Validity::Unknown,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Validity::Current => "current",
            Validity::Pending => "pending",
            Validity::Stale => "stale",
            Validity::Unknown => "unknown",
        }
    }

    pub fn of(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|v| v.as_str() == text)
    }

    pub fn index(self) -> usize {
        self as usize
    }
}

/// A known state's outcome (`KnownOutcome`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Outcome {
    Pass,
    Fail,
    Skip,
    Unknown,
}

impl Outcome {
    pub const ALL: [Outcome; 4] = [
        Outcome::Pass,
        Outcome::Fail,
        Outcome::Skip,
        Outcome::Unknown,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Outcome::Pass => "pass",
            Outcome::Fail => "fail",
            Outcome::Skip => "skip",
            Outcome::Unknown => "unknown",
        }
    }

    pub fn of(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|o| o.as_str() == text)
    }

    pub fn index(self) -> usize {
        self as usize
    }
}

/// A check's kind (`CheckId["kind"]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Test,
    File,
    Setup,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Test, Kind::File, Kind::Setup];

    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Test => "test",
            Kind::File => "file",
            Kind::Setup => "setup",
        }
    }

    pub fn of(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.as_str() == text)
    }

    pub fn index(self) -> usize {
        self as usize
    }
}

/// A pending state's or a key row's phase (`PendingPhase`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Phase {
    Queued,
    Running,
}

impl Phase {
    pub fn as_str(self) -> &'static str {
        match self {
            Phase::Queued => "queued",
            Phase::Running => "running",
        }
    }

    pub fn of(text: &str) -> Option<Self> {
        match text {
            "queued" => Some(Phase::Queued),
            "running" => Some(Phase::Running),
            _ => None,
        }
    }
}

/// A check's identity (`CheckId`): a file-level check or a global setup has no full name.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CheckId {
    pub kind: Kind,
    pub project: String,
    pub test_path: String,
    /// `Some` for a test.
    pub full_name: Option<String>,
}

impl CheckId {
    /// `checkIdentity`: kind, project, path and a test's name joined by NULs.
    pub fn identity(&self) -> String {
        let name = self.full_name.as_deref().unwrap_or("");
        format!(
            "{}\0{}\0{}\0{}",
            self.kind.as_str(),
            self.project,
            self.test_path,
            name
        )
    }

    pub fn test_file(&self) -> TestFileRef {
        TestFileRef::new(self.project.as_str(), self.test_path.as_str())
    }

    pub fn json(&self) -> Value {
        let mut o = Object::new();
        o.insert("kind", self.kind.as_str());
        o.insert("project", self.project.as_str());
        o.insert("testPath", self.test_path.as_str());
        if let Some(name) = &self.full_name {
            o.insert("fullName", name.as_str());
        }
        Value::Object(o)
    }
}

/// Where a result came from (`ResultOrigin`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Origin {
    Own,
    Inherited {
        worktree_id: String,
        commit: Option<String>,
    },
    Imported {
        import_id: String,
        commit: Option<String>,
    },
}

/// A source location (`SourceLocation`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    pub path: String,
    pub line: i64,
    pub column: i64,
}

impl Location {
    pub fn json(&self) -> Value {
        squeal_json::object! {
            "path" => self.path.as_str(),
            "line" => self.line,
            "column" => self.column,
        }
    }

    pub fn from_json(value: &Value) -> Option<Self> {
        Some(Self {
            path: value.get("path")?.as_str()?.to_owned(),
            line: number(value.get("line")?)?,
            column: number(value.get("column")?)?,
        })
    }
}

/// A JSON number as an integer: an integer, or a real that is whole.
pub fn number(value: &Value) -> Option<i64> {
    match value {
        Value::Int(n) => Some(*n),
        Value::Real(x) if x.fract() == 0.0 && x.is_finite() => Some(*x as i64),
        _ => None,
    }
}

/// A known state (`KnownState`).
#[derive(Debug, Clone, PartialEq)]
pub struct KnownState {
    pub check: CheckId,
    pub outcome: Outcome,
    pub validity: Validity,
    pub pending_phase: Option<Phase>,
    pub observed_at: Option<i64>,
    pub commit: Option<String>,
    pub origin: Option<Origin>,
    pub duration_ms: Option<i64>,
    pub location: Option<Location>,
    pub summary: Option<String>,
    pub fingerprint: Option<String>,
}

/// A `test_file_keys` row (`TestFileKeyRecord`).
#[derive(Debug, Clone, PartialEq)]
pub struct KeyRow {
    pub test_file: TestFileRef,
    /// `None` for a file its runner could not key.
    pub key: Option<String>,
    pub revision: i64,
    pub pending: Option<Phase>,
}

/// A `runs` row (`RunRecord`).
#[derive(Debug, Clone, PartialEq)]
pub struct RunRecord {
    pub id: String,
    pub revision: i64,
    pub test_files: Vec<TestFileRef>,
    pub started_at: i64,
}

/// A `checkpoints` row (`CheckpointRecord`), with its lane when it is a one-lane one.
#[derive(Debug, Clone, PartialEq)]
pub struct Checkpoint {
    pub id: String,
    pub revision: i64,
    pub completed_at: Option<i64>,
    /// `end_state`; `None` while it runs.
    pub end: Option<String>,
    pub lane: Option<String>,
}

/// `{ current, pending, stale, unknown }`.
pub fn validity_counts(counts: &[i64; 4]) -> Value {
    let mut o = Object::new();
    for v in Validity::ALL {
        o.insert(v.as_str(), counts[v.index()]);
    }
    Value::Object(o)
}

/// `{ pass, fail, skip, unknown }`.
pub fn outcome_counts(counts: &[i64; 4]) -> Value {
    let mut o = Object::new();
    for v in Outcome::ALL {
        o.insert(v.as_str(), counts[v.index()]);
    }
    Value::Object(o)
}

/// `{ ...first, ...second, onRequest? }`: pending work by phase, `onRequest` only when not zero
/// (`withoutZero`, `phasesWithoutZero`), its first two keys in `order`.
pub fn by_phase(order: [(&str, i64); 2], on_request: i64) -> Value {
    let mut o = Object::new();
    for (key, n) in order {
        o.insert(key, n);
    }
    if on_request != 0 {
        o.insert("onRequest", on_request);
    }
    Value::Object(o)
}
