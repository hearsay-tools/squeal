//! 032-1209: a revision that arrives during a lint call supersedes its pass. What
//! the tool really read has a key, so the next pass must not start it again.
use super::*;
use squeal_keys::files::blob_hash;
use squeal_lint::{
    core::LintTool,
    pass::{LintPass, LintPassOptions, LintPolicy, LintRevision},
    provider::oxlint::{OxlintOptions, OxlintProvider},
};
use std::{fs, os::unix::fs::PermissionsExt, path::Path};

/// Stands for Node with oxlint and a plugin that imports `dep.js`. Every lint call
/// is one line in `../calls` and waits for `../go`.
const TOOL: &str = r#"#!/bin/sh
kind=lint
for a; do case $a in --print-config) kind=config ;; --debug) kind=debug ;; esac; done
while [ $# -gt 0 ] && [ "$1" != -- ]; do shift; done
[ $# -gt 0 ] && shift
echo "{\"reads\":[[\"$PWD/dep.js\",[\"$(git hash-object dep.js)\"]]],\"unobserved\":[],\"started\":null,\"uncaught\":null}" > "$SQUEAL_OXLINT_OBSERVE"
case $kind in
config) echo '{"jsPlugins":["./plugin.js"]}' ;;
debug) printf '%s\n' "$@" ;;
lint)
    echo "$*" >> ../calls
    n=0
    while [ ! -f ../go ] && [ $n -lt 1000 ]; do sleep .01; n=$((n+1)); done
    echo "{\"number_of_files\":$#,\"diagnostics\":[]}" ;;
esac
"#;
const PATHS: [&str; 6] = [
    ".oxlintrc.json",
    "a.js",
    "b.js",
    "c.js",
    "dep.js",
    "plugin.js",
];

struct Tree {
    root: std::path::PathBuf,
    db: Arc<Backend>,
    _writers: Writers,
    _tmp: tempfile::TempDir,
}
impl Tree {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().canonicalize().unwrap();
        let root = home.join("repo");
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&root)
            .unwrap();
        crate::common::git(&root, &["init", "-q"]);
        fs::create_dir_all(root.join("node_modules/oxlint")).unwrap();
        for (name, text) in [
            (
                "node_modules/oxlint/package.json",
                r#"{"version":"1.90.0"}"#,
            ),
            (".oxlintrc.json", r#"{"jsPlugins":["./plugin.js"]}"#),
            ("plugin.js", "import './dep.js';"),
            ("dep.js", "1;"),
            ("a.js", "1;"),
            ("b.js", "1;"),
            ("c.js", "1;"),
            ("../node", TOOL),
        ] {
            fs::write(root.join(name), text).unwrap();
        }
        fs::set_permissions(home.join("node"), fs::Permissions::from_mode(0o700)).unwrap();
        let scratch = Scratch::initialize(&root).unwrap();
        let writers = Writers::open(&scratch).unwrap();
        let db = Backend {
            pids: Default::default(),
            kind: StoreKind::Lint,
            scratch,
            permits: None,
            id: "root".into(),
            writer: writers.writer(StoreKind::Lint),
            shared: Default::default(),
            active: Default::default(),
            broken: Default::default(),
            bell: crate::bell::Bell::new().unwrap().0,
        };
        Self {
            root,
            db: Arc::new(db),
            _writers: writers,
            _tmp: tmp,
        }
    }
    fn out(&self, name: &str) -> std::path::PathBuf {
        self.root.parent().unwrap().join(name)
    }
    fn pass(&self) -> LintPass<OxlintProvider> {
        let mut options = OxlintOptions::new(
            &self.root,
            self.out("node"),
            std::env::vars_os().collect(),
            self.root.parent().unwrap(),
        );
        options.env.remove(std::ffi::OsStr::new("VP_VERSION"));
        LintPass::with_backend(
            LintPassOptions::new(&self.root, "root", LintTool::Oxlint, ObjectFormat::Sha1, 26),
            self.db.clone(),
            OxlintProvider::new(options),
        )
    }
    fn revision(&self, n: i64, changed: &str) -> LintRevision {
        let blob = |p: &str| blob_hash(&fs::read(self.root.join(p)).unwrap(), ObjectFormat::Sha1);
        LintRevision {
            revision: n,
            now: n * 1000,
            files: PATHS.iter().map(|p| (p.to_string(), blob(p))).collect(),
            changes: vec![(n, changed.into())],
            ..Default::default()
        }
    }
    fn rows(&self, sql: &str) -> Vec<String> {
        let rows = self.db.read(|tx| {
            let mut query = tx.prepare(sql)?;
            let rows: rusqlite::Result<Vec<String>> = query.query_map([], |r| r.get(0))?.collect();
            rows
        });
        rows.unwrap()
    }
    fn results(&self) -> Vec<String> {
        self.rows("SELECT c.path FROM results r JOIN checks c ON c.id=r.check_id ORDER BY 1")
    }
    fn calls(&self) -> usize {
        let calls = fs::read_to_string(self.out("calls")).unwrap_or_default();
        calls.lines().count()
    }
    /// One pass, superseded by `during` while its first lint call runs.
    fn superseded(&self, pass: &mut LintPass<OxlintProvider>, during: impl FnOnce(&Path) + Send) {
        thread::scope(|scope| {
            scope.spawn(|| {
                let end = Instant::now() + Duration::from_secs(10);
                while self.calls() == 0 && Instant::now() < end {
                    thread::sleep(Duration::from_millis(5));
                }
                during(&self.root);
                self.db.shared.generation.fetch_add(1, Ordering::AcqRel);
                fs::write(self.out("go"), "").unwrap();
            });
            let run = pass.run_until(&self.revision(1, "a.js"), &policy(), || self.db.stale());
            assert!(run.is_err(), "the superseded pass must not settle: {run:?}");
        });
        assert_eq!(self.calls(), 1);
        assert!(!self.db.broken.load(Ordering::Acquire));
        // Only results by key: no state, transition or record of a refused pass.
        assert!(
            self.rows("SELECT outcome FROM states WHERE outcome<>'pending'")
                .is_empty()
        );
        assert!(self.rows("SELECT kind FROM transitions").is_empty());
    }
    fn next(&self) {
        let now = self.db.shared.generation.load(Ordering::Acquire);
        self.db.active.store(now, Ordering::Release);
    }
}
fn policy() -> LintPolicy {
    LintPolicy {
        enabled: true,
        include: vec!["?.js".into()],
        ..Default::default()
    }
}

#[test]
fn a_superseded_lint_call_is_not_started_again() {
    let t = Tree::new();
    let mut pass = t.pass();
    t.superseded(&mut pass, |root| {
        fs::write(root.join("note.txt"), "").unwrap()
    });
    assert_eq!(t.results(), ["a.js", "b.js", "c.js"]);
    t.next();
    let report = pass.run(&t.revision(2, "note.txt"), &policy()).unwrap();
    assert_eq!((report.linted, report.hits), (0, 3));
    assert_eq!(t.calls(), 1);
    assert_eq!(t.rows("SELECT outcome FROM states"), ["pass"; 3]);
}

#[test]
fn bytes_that_moved_during_a_superseded_call_leave_no_result() {
    // The linted file itself, then what every file's key holds.
    for (name, kept) in [
        ("b.js", &["a.js", "c.js"][..]),
        (".oxlintrc.json", &[][..]),
        ("plugin.js", &[][..]),
        ("dep.js", &[][..]),
    ] {
        let t = Tree::new();
        let mut pass = t.pass();
        t.superseded(&mut pass, |root| {
            let text = fs::read_to_string(root.join(name)).unwrap();
            fs::write(root.join(name), text + " ").unwrap();
        });
        assert_eq!(t.results(), kept, "{name}");
        t.next();
        let report = pass.run(&t.revision(2, name), &policy()).unwrap();
        assert_eq!((report.linted, report.hits), (3 - kept.len(), kept.len()));
        assert_eq!(t.rows("SELECT outcome FROM states"), ["pass"; 3], "{name}");
    }
}

#[test]
fn a_stopped_lane_writes_no_late_result() {
    let t = Tree::new();
    t.superseded(&mut t.pass(), |_| {
        t.db.shared.slot.lock().unwrap().stopped = true;
    });
    assert!(t.results().is_empty());
}
