//! 023 D1/D3: one comparison, with either independently keyed or daemon-owned sides.
mod active;
mod args;
mod checkout;
mod estimate;
mod idle;
mod inputs;
mod keyed;
mod preflight;
mod progress;
mod queue;
mod render;
mod report;
mod state;
use crate::{
    Io,
    code_gate::{list, names, set, strings, text},
};
use args::Args;
use squeal_ci::git_names::git;
use squeal_json::{Value, object};
use squeal_keys::js::{compare_utf16, sorted_unique};
use squeal_store::{StoreKind, layout, repos::TestFileRef as File};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

struct Call {
    args: Args,
    root: PathBuf,
    common: PathBuf,
    store: PathBuf,
    own: String,
    commit: String,
    time: f64,
    paths: Vec<String>,
    blobs: HashMap<String, String>,
    changed: Vec<String>,
    start: Instant,
}
fn quote(word: &str) -> String {
    squeal_text::words::shell_word(&word.into()).to_string()
}
fn selects(dir: &str, path: &str) -> bool {
    dir.is_empty() || path == dir || path.strip_prefix(dir).is_some_and(|s| s.starts_with('/'))
}
fn known(s: &Value) -> bool {
    matches!(s["state"].as_str(), Some("pass" | "fail"))
}
fn undetermined(why: &str) -> Value {
    object! {"state"=>"not determined","reason"=>why}
}
#[derive(Default)]
struct Side {
    // The scheduler may already consider an uncertified shared result settled.
    unverified: HashSet<File>,
    states: HashMap<File, Value>,
    selected: HashSet<File>,
    affected: HashSet<File>,
    refused: HashSet<String>,
    readers: HashSet<String>,
}
impl Side {
    fn pick(&mut self, call: &Call, file: &File, loads: &[String]) {
        if call.paths.is_empty() || call.paths.iter().any(|p| selects(p, &file.path)) {
            self.selected.insert(file.clone());
        }
        for path in &call.paths {
            if loads.contains(path) {
                self.selected.insert(file.clone());
                self.readers.insert(path.clone());
            }
        }
    }
}
type CheckoutChange = (String, &'static str);
struct Comparison {
    at: Side,
    now: Side,
    source: Value,
    checkout: Option<i64>,
    checked: Option<i64>,
    failure: Option<String>,
    changed: Option<CheckoutChange>,
    run: Value,
    selects: Option<i64>,
}
impl Comparison {
    fn new(now: Side, source: Value) -> Self {
        Self {
            at: Side::default(),
            now,
            source,
            checkout: None,
            checked: None,
            failure: None,
            changed: None,
            run: Value::Null,
            selects: None,
        }
    }
}
impl Call {
    fn short(&self) -> &str {
        &self.commit[..9]
    }
    fn execute(self, io: &mut Io<'_>) -> Result<u8, String> {
        if !self.args.json {
            let at = self.short();
            let msg = if self.args.active {
                format!("asking the commit daemon at {at} and this worktree's daemon")
            } else {
                format!("keying test files at {at} in a temporary checkout")
            };
            let _ = writeln!(io.stderr, "squeal: {msg}");
        }
        crate::status_wait::look::first(&io.cwd, io.stderr, "status --at");
        let sides = if self.args.active {
            active::compare(&self, &mut *io.stderr)?
        } else {
            keyed::compare(&self)?
        };
        let (report, code) = self.report(sides)?;
        let out = if self.args.json {
            squeal_json::to_string_pretty(&report)
        } else {
            render::format(&self, &report, io.now)
        };
        let _ = writeln!(io.stdout, "{out}");
        Ok(code)
    }
}
pub(super) fn run(words: &[String], io: &mut Io<'_>) -> u8 {
    let args = match Args::parse(words) {
        Ok(a) => a,
        Err(e) => {
            let _ = writeln!(io.stderr, "squeal status: {e}");
            if e != args::TIMEOUT {
                let _ = write!(io.stderr, "\n{}", crate::HELP);
            }
            return 2;
        }
    };
    match Call::locate(args, io, false).and_then(|call| call.execute(io)) {
        Ok(code) => code,
        Err(e) => {
            let _ = writeln!(io.stderr, "squeal status --at: {e}");
            2
        }
    }
}

// A detached checkout lease must not record a slow status call in the caller's store.
pub(super) fn owner(args: &[String], io: &Io<'_>) -> Option<u8> {
    let (first, rest) = args.split_first()?;
    if first != "--commit-lease" {
        return None;
    }
    let result = Args::parse(rest)
        .and_then(|a| Call::locate(a, io, true))
        .and_then(|mut c| checkout::serve(&mut c));
    Some(if result.is_ok() { 0 } else { 2 })
}
