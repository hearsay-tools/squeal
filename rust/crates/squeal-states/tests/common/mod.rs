//! What the golden tests share: a temporary directory, a worktree root rebuilt from its recorded
//! files, and the policy facts as `test/contracts/status-states/facts.ts` prints them.

#![allow(dead_code)]

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use squeal_json::{Object, Value};
use squeal_states::PolicyView;
use squeal_states::model::TestFileRef;

pub fn contract(name: &str) -> String {
    let path = format!(
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../../test/contracts/{}"),
        name
    );
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

pub struct TempDir(pub PathBuf);

impl TempDir {
    pub fn new() -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let name = format!(
            "squeal-states-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        );
        let path = std::env::temp_dir().join(name);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A root holding `files` (`root-files.ts`: a name's text, or `null` for a directory); `None`
/// for a root that does not exist.
pub fn root_of(files: &Value) -> Option<TempDir> {
    if files.is_null() {
        return None;
    }
    let dir = TempDir::new();
    let files = files.as_object().expect("the root's files: an object");
    for (name, content) in files.iter() {
        let at = dir.0.join(name.as_str().expect("a well-formed file name"));
        match content {
            Value::Null => fs::create_dir(at).unwrap(),
            Value::String(text) => {
                let text = text.as_str().expect("a file's text: well-formed");
                fs::write(at, text).unwrap();
            }
            other => panic!("a file's text or null, got {other:?}"),
        }
    }
    Some(dir)
}

/// A `{ project, path }` of the golden; a value of another type fails.
pub fn test_file(value: &Value) -> TestFileRef {
    TestFileRef::from_json(value).unwrap_or_else(|| panic!("a test file, got {value:?}"))
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// `policyFacts(root, refs)` (`facts.ts`), read through `view`.
pub fn facts_json(view: &dyn PolicyView, refs: &[TestFileRef]) -> Value {
    let mut files: Vec<&TestFileRef> = Vec::new();
    for file in refs {
        if !files.iter().any(|f| f.id() == file.id()) {
            files.push(file);
        }
    }
    // `.sort()` by `testFileId` with `<`: UTF-16 code-unit order.
    files.sort_by_key(|f| units(&f.id()));
    let mut out = Object::new();
    out.insert("checks", view.checks());
    out.insert(
        "slow",
        view.slow().map(|slow| {
            let mut o = Object::new();
            o.insert("slowGlobs", slow.slow_globs.clone());
            o.insert("stopWaitMs", slow.stop_wait_ms);
            o.insert("maxHolds", slow.max_holds);
            o.insert("pausesOnly", slow.pauses_only);
            o
        }),
    );
    let groups: Vec<Value> = view
        .groups()
        .iter()
        .map(|g| {
            let mut o = Object::new();
            o.insert("name", g.name.as_str());
            o.insert("index", g.index);
            o.insert("at", g.at.as_str());
            o.insert("after", g.after.clone());
            o.insert("quietMs", g.quiet_ms);
            o.insert("select", g.select.as_str());
            o.insert("stopRequires", g.stop_requires);
            Value::Object(o)
        })
        .collect();
    out.insert("groups", groups);
    out.insert("stopWaitBoundMs", view.stop_wait_bound_ms());
    out.insert("slowMaxParallel", view.slow_max_parallel());
    out.insert("listingRunners", view.listing_runners().to_vec());
    let listed: Vec<Value> = files
        .iter()
        .map(|f| {
            let mut o = Object::new();
            o.insert("project", f.project.as_str());
            o.insert("path", f.path.as_str());
            o.insert("group", view.group_of(f));
            o.insert("slow", view.is_slow(f));
            Value::Object(o)
        })
        .collect();
    out.insert("files", listed);
    out.insert("onStart", view.baseline_on_start());
    out.insert("timeoutMs", view.runner_timeout_ms());
    out.insert("slowTrigger", view.slow_trigger());
    let mut kinds = Object::new();
    for f in &files {
        if kinds.get(&f.project).is_none() {
            kinds.insert(f.project.as_str(), view.runner_kind(&f.project));
        }
    }
    out.insert("runnerKinds", kinds);
    Value::Object(out)
}
