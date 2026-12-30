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

/// Stands for Node with oxlint, which prints `../print` as its config. Every lint
/// call is one line in `../calls`, waits for `../go`, reads its files by their
/// paths, says so in `../read` and waits for `../end`.
const TOOL: &str = r#"#!/bin/sh
kind=lint
until_there() { n=0; while [ ! -f "$1" ] && [ $n -lt 1000 ]; do sleep .01; n=$((n+1)); done; }
for a; do case $a in --print-config) kind=config ;; --debug) kind=debug ;; esac; done
while [ $# -gt 0 ] && [ "$1" != -- ]; do shift; done
[ $# -gt 0 ] && shift
[ -z "$SQUEAL_OXLINT_OBSERVE" ] || echo '{"reads":[],"unobserved":[],"started":null,"uncaught":null}' > "$SQUEAL_OXLINT_OBSERVE"
case $kind in
config) cat ../print ;;
debug) printf '%s\n' "$@" ;;
lint)
    echo "$*" >> ../calls
    until_there ../go
    found=
    for f; do
        if grep -q debugger "$f" && ! cat .oxlintrc.json extended.json | grep -q off; then
            found="$found${found:+,}{\"message\":\"no\",\"code\":\"no-debugger\",\"severity\":\"error\",\"filename\":\"$f\"}"
        fi
    done
    : > ../read
    until_there ../end
    echo "{\"number_of_files\":$#,\"diagnostics\":[$found]}"
    [ -z "$found" ] ;;
esac
"#;
const CONFIG: &str = r#"{"extends":["./extended.json"]}"#;
const PATHS: [&str; 7] = [
    ".oxlintrc.json",
    "a.js",
    "b.js",
    "c.js",
    "extended.json",
    "plugged.json",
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
        Self::of(CONFIG, "{}")
    }
    fn of(config: &str, print: &str) -> Self {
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
            (".oxlintrc.json", config),
            ("../print", print),
            ("extended.json", "{}"),
            ("plugged.json", r#"{"jsPlugins":["./plugin.js"]}"#),
            ("plugin.js", "1;"),
            ("a.js", "1;"),
            ("b.js", "1;"),
            ("c.js", "1;"),
            ("../node", TOOL),
        ] {
            fs::write(root.join(name), text).unwrap();
        }
        // An input that is as new as the pass itself proves nothing.
        thread::sleep(Duration::from_millis(60));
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
            now: crate::registration::epoch().unwrap(),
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
    /// One pass, superseded while its first lint call runs: by `during` before
    /// the tool reads its files, then by `after`.
    fn superseded(
        &self,
        pass: &mut LintPass<OxlintProvider>,
        during: impl FnOnce(&Path) + Send,
        after: impl FnOnce(&Path) + Send,
    ) {
        thread::scope(|scope| {
            scope.spawn(|| {
                let end = Instant::now() + Duration::from_secs(10);
                let wait = |name| {
                    while !self.out(name).exists() && Instant::now() < end {
                        thread::sleep(Duration::from_millis(5));
                    }
                };
                wait("calls");
                during(&self.root);
                self.db.shared.generation.fetch_add(1, Ordering::AcqRel);
                fs::write(self.out("go"), "").unwrap();
                wait("read");
                after(&self.root);
                fs::write(self.out("end"), "").unwrap();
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
/// Without the kernel's names, what these tests write beside the root counts.
fn kept(paths: &'static [&'static str]) -> &'static [&'static str] {
    if cfg!(target_os = "linux") {
        paths
    } else {
        &[]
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
    let unrelated = |root: &Path| {
        // An editor's save, and what a test runner writes beside its config.
        fs::write(root.join("note.tmp"), "").unwrap();
        fs::rename(root.join("note.tmp"), root.join("note.txt")).unwrap();
        fs::write(root.join("made.mjs"), "").unwrap();
        fs::remove_file(root.join("made.mjs")).unwrap();
    };
    t.superseded(&mut pass, unrelated, unrelated);
    // Only the kernel's names tell those from an input that came and went.
    if !cfg!(target_os = "linux") {
        return assert!(t.results().is_empty());
    }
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
        ("extended.json", &[][..]),
    ] {
        let (t, kept) = (Tree::new(), self::kept(kept));
        let mut pass = t.pass();
        let during = |root: &Path| {
            let text = fs::read_to_string(root.join(name)).unwrap();
            fs::write(root.join(name), text + " ").unwrap();
        };
        t.superseded(&mut pass, during, |_| ());
        assert_eq!(t.results(), kept, "{name}");
        t.next();
        let report = pass.run(&t.revision(2, name), &policy()).unwrap();
        assert_eq!((report.linted, report.hits), (3 - kept.len(), kept.len()));
        assert_eq!(t.rows("SELECT outcome FROM states"), ["pass"; 3], "{name}");
    }
}

/// The revision that supersedes the call tells of another file each time: the
/// news of the change that came and went is still on its way.
#[test]
fn bytes_that_went_and_came_during_a_superseded_call_leave_no_result() {
    let off = r#"{"extends":["./extended.json"],"rules":{"no-debugger":"off"}}"#;
    for (name, between, kept) in [
        ("b.js", "1;", &["a.js", "c.js"][..]),
        (".oxlintrc.json", off, &[][..]),
        ("oxlint.config.ts", "off", &[][..]),
        ("../.oxlintrc.json", off, &[][..]),
        (
            "extended.json",
            r#"{"rules":{"no-debugger":"off"}}"#,
            &[][..],
        ),
    ] {
        let (t, kept) = (Tree::new(), self::kept(kept));
        fs::write(t.root.join("b.js"), "debugger;").unwrap();
        fs::write(t.root.join("note.txt"), "").unwrap();
        thread::sleep(Duration::from_millis(60));
        let old = fs::read(t.root.join(name)).ok();
        let put = |text: Option<&[u8]>| match text {
            Some(text) => fs::write(t.root.join(name), text).unwrap(),
            None => fs::remove_file(t.root.join(name)).unwrap(),
        };
        let mut pass = t.pass();
        let during = |root: &Path| {
            put(Some(between.as_bytes()));
            fs::write(root.join("note.txt"), "news").unwrap();
        };
        t.superseded(&mut pass, during, |_| put(old.as_deref()));
        assert_eq!(t.results(), kept, "{name}");
        t.next();
        let report = pass.run(&t.revision(2, "note.txt"), &policy()).unwrap();
        assert_eq!((report.linted, report.hits), (3 - kept.len(), kept.len()));
        let sql = "SELECT s.outcome FROM states s JOIN checks c ON c.id=s.check_id ORDER BY path";
        assert_eq!(t.rows(sql), ["pass", "fail", "pass"], "{name}");
    }
}

/// Its code can look up what no key holds. What cannot be told counts as such code.
#[test]
fn a_call_that_may_run_a_plugin_keeps_nothing_when_a_name_came() {
    let plugin = r#"{"jsPlugins":["./plugin.js"]}"#;
    for (config, print) in [
        (plugin, "{}"),
        (
            r#"{"jsPlugins":[{"name":"p","specifier":"./plugin.js"}]}"#,
            "{}",
        ),
        (
            r#"{"overrides":[{"files":["*"],"jsPlugins":["./plugin.js"]}]}"#,
            "{}",
        ),
        (r#"{"extends":["./plugged.json"]}"#, "{}"),
        (CONFIG, plugin),
        (CONFIG, "no JSON"),
    ] {
        let t = Tree::of(config, print);
        let mut pass = t.pass();
        let name = |root: &Path| fs::write(root.join("new.txt"), "").unwrap();
        t.superseded(&mut pass, name, |_| ());
        assert!(t.results().is_empty(), "{config} {print}");
        t.next();
        let report = pass.run(&t.revision(2, "note.txt"), &policy()).unwrap();
        assert_eq!((report.linted, report.hits), (3, 0), "{config} {print}");
        assert_eq!(t.calls(), 2, "{config} {print}");
    }
}

/// On a file system with whole seconds such a write can leave no trace at all.
#[test]
fn a_file_with_a_second_name_is_not_kept() {
    let t = Tree::new();
    fs::hard_link(t.root.join("b.js"), t.out("alias")).unwrap();
    thread::sleep(Duration::from_millis(60));
    t.superseded(&mut t.pass(), |_| (), |_| ());
    assert_eq!(t.results(), kept(&["a.js", "c.js"]));
}

#[test]
fn a_stopped_lane_writes_no_late_result() {
    let t = Tree::new();
    let stop = |_: &Path| t.db.shared.slot.lock().unwrap().stopped = true;
    t.superseded(&mut t.pass(), stop, |_| ());
    assert!(t.results().is_empty());
}
