//! `model.ts`'s types (spec 014 D11) that more than one stage passes, each field as TypeScript
//! types it: numbers `f64`, paths and text `String` (they come from `/proc`, a command line or
//! a store's UTF-8 text, none of which can hold a lone surrogate).

/// `PsUnknown`: what a stage could not read, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PsUnknown {
    pub what: String,
    pub why: String,
}

impl PsUnknown {
    pub fn new(what: impl Into<String>, why: impl Into<String>) -> Self {
        Self {
            what: what.into(),
            why: why.into(),
        }
    }
}

/// `PsPlaces`: where `ps` looks. The command fills it from its environment.
#[derive(Debug, Clone, PartialEq)]
pub struct PsPlaces {
    pub uid: f64,
    pub home: String,
    /// The user-level config file, `userConfigPath(env)`.
    pub user_config: String,
    /// `$XDG_RUNTIME_DIR`; `None` when unset.
    pub runtime_dir: Option<String>,
    /// `/tmp`, `os.tmpdir()`.
    pub temp_dir: String,
    /// The current repository's common dir; `None` outside one.
    pub common_dir: Option<String>,
    /// `<cache>/squeal/checkouts`; `None`: by default under `XDG_CACHE_HOME` or `home`.
    pub checkouts_root: Option<String>,
    /// `remote-machines.json`; `None`: not read.
    pub remote_machines: Option<String>,
}

/// `PsTier`: one open run of a daemon.
#[derive(Debug, Clone, PartialEq)]
pub struct PsTier {
    pub run_id: String,
    pub lane: Option<String>,
    pub files: f64,
    pub started_at: f64,
    pub checkpoint_id: Option<String>,
}

/// `PsCheckpoint`: one open checkpoint of a daemon.
#[derive(Debug, Clone, PartialEq)]
pub struct PsCheckpoint {
    pub id: String,
    pub started_at: f64,
    pub lane: Option<String>,
    pub files: f64,
}

/// `Mark`: `<token>`, `<token>:<lane>` or `<token>:<lane>#<runId>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    pub token: String,
    /// `None` for the bare mark and for a run told no lane (`<token>:`).
    pub lane: Option<String>,
    pub run_id: Option<String>,
}

/// `ProcessOwner`: what ties processes to a daemon.
#[derive(Debug, Clone, PartialEq)]
pub struct ProcessOwner {
    pub pid: f64,
    /// A clone server's workers need not carry the legacy environment mark.
    pub native: bool,
    /// `None` when unread: then only ancestry ties a process to it. A JavaScript string, which
    /// a mark's token (decoded from bytes) never equals when it holds a lone surrogate.
    pub token: Option<squeal_json::JsString>,
    pub tiers: Vec<PsTier>,
}

/// `TestProcessModel`.
#[derive(Debug, Clone, PartialEq)]
pub struct TestProcessModel {
    pub pid: f64,
    pub daemon_pid: f64,
    pub escaped: bool,
    pub lane: Option<String>,
    pub run_id: Option<String>,
    pub runner: Option<String>,
    pub files: Option<Vec<String>>,
    pub descendants: Vec<f64>,
}

/// `RunnerHostModel`.
#[derive(Debug, Clone, PartialEq)]
pub struct RunnerHostModel {
    pub pid: f64,
    pub daemon_pid: f64,
    pub runner: Option<String>,
    /// The SSH destination of a remote host; `None` for a local one.
    pub target: Option<String>,
}

/// One of `Attribution["unowned"]`.
#[derive(Debug, Clone, PartialEq)]
pub struct Unowned {
    pub pid: f64,
    pub mark: String,
}

/// `Attribution`.
#[derive(Debug, Clone, PartialEq)]
pub struct Attribution {
    pub processes: Vec<TestProcessModel>,
    /// `None` where TypeScript leaves `hosts` out: none read.
    pub hosts: Option<Vec<RunnerHostModel>>,
    pub unowned: Vec<Unowned>,
}
