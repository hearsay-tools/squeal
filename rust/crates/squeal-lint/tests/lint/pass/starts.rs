//! 032-1209: how often a backlog starts the tool. A script stands for Node and
//! oxlint, writes one line per start beside the worktree and answers for its files.
use super::super::oxlint::script;
use super::*;
use std::time::Duration;

pub(super) const CONFIG: &str = ".oxlintrc.json";
/// `*hang*` never ends, `*crash*` ends by a signal. `../during` runs inside a lint call.
pub(super) const TOOL: &str = r#"kind=lint
for a; do case $a in --print-config) kind=config ;; --debug) kind=debug ;; esac; done
while [ $# -gt 0 ] && [ "$1" != -- ]; do shift; done
[ $# -gt 0 ] && shift
echo "$kind $# $*" >> ../starts
[ -z "$SQUEAL_OXLINT_OBSERVE" ] || echo '{"reads":[],"unobserved":[],"started":null,"uncaught":null}' > "$SQUEAL_OXLINT_OBSERVE"
case $kind in
config) echo '{}' ;;
debug) printf '%s\n' "$@" ;;
lint)
    sleep .1
    [ ! -f ../during ] || . ../during
    case " $* " in
    *hang*) sleep 60 ;;
    *crash*) kill -9 $$ ;;
    esac
    echo "{\"number_of_files\":$#,\"diagnostics\":[]}" ;;
esac"#;

pub(super) struct Tree<P: LintProvider = OxlintProvider> {
    pub dir: tempfile::TempDir,
    pub names: Vec<String>,
    pub db: SharedLintStore,
    pub pass: LintPass<P>,
}
impl Tree {
    fn new(files: usize, odd: &[&str]) -> Self {
        let names = (0..files).map(|i| format!("f{i:03}.js"));
        let names = names.chain(odd.iter().map(|s| s.to_string()));
        Self::of(names.collect(), TOOL, |tool| tool)
    }
}
impl<P: LintProvider> Tree<P> {
    pub fn of(names: Vec<String>, tool: &str, wrap: impl FnOnce(OxlintProvider) -> P) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("repo");
        fs::create_dir_all(root.join("node_modules/oxlint")).unwrap();
        fs::write(
            root.join("node_modules/oxlint/package.json"),
            r#"{"version":"1.65.0"}"#,
        )
        .unwrap();
        fs::write(root.join(CONFIG), r#"{"rules":{"no-debugger":"error"}}"#).unwrap();
        for name in &names {
            fs::write(root.join(name), "1;").unwrap();
        }
        let mut options = OxlintOptions::new(
            &root,
            script(dir.path(), tool),
            std::env::vars_os().collect(),
            dir.path(),
        );
        options.env.remove(std::ffi::OsStr::new("VP_VERSION"));
        options.guard = Duration::from_secs(2);
        let db = store(dir.path());
        let pass = LintPass::new(
            LintPassOptions::new(&root, "w", LintTool::Oxlint, ObjectFormat::Sha1, 26),
            db.clone(),
            wrap(OxlintProvider::new(options)),
        );
        Self {
            dir,
            names,
            db,
            pass,
        }
    }
    fn write(&self, name: &str, text: &str) {
        fs::write(self.dir.path().join("repo").join(name), text).unwrap();
    }
    pub fn revision(&self, n: i64, changed: &[&str]) -> LintRevision {
        let mut paths: Vec<_> = self.names.iter().map(String::as_str).collect();
        paths.push(CONFIG);
        LintRevision {
            changes: changed.iter().map(|p| (n, p.to_string())).collect(),
            ..revision(&self.dir.path().join("repo"), n, &paths, CONFIG)
        }
    }
    /// The files of every start of `kind` since the last look.
    fn starts(&self) -> Vec<(String, Vec<String>)> {
        let log = self.dir.path().join("starts");
        let text = fs::read_to_string(&log).unwrap_or_default();
        fs::write(log, "").unwrap();
        text.lines()
            .map(|line| {
                let mut words = line.split(' ').map(str::to_owned);
                let kind = words.next().unwrap();
                let count: usize = words.next().unwrap().parse().unwrap();
                (kind, words.take(count).collect())
            })
            .collect()
    }
    fn outcome(&self, outcome: LintOutcome) -> Vec<String> {
        let db = self.db.lock().unwrap();
        db.states("w", Default::default())
            .unwrap()
            .into_iter()
            .filter(|s| s.outcome == outcome)
            .map(|s| s.check.path)
            .collect()
    }
}
fn lints(starts: &[(String, Vec<String>)]) -> Vec<&Vec<String>> {
    let lints = starts.iter().filter(|(kind, _)| kind == "lint");
    lints.map(|(_, files)| files).collect()
}
pub(super) fn every() -> LintPolicy {
    LintPolicy {
        include: vec!["*.js".into()],
        ..policy()
    }
}

#[test]
fn a_whole_relint_asks_for_its_files_once_and_starts_few_lints() {
    let mut t = Tree::new(600, &[]);
    for n in 1..=2 {
        t.write(CONFIG, &format!(r#"{{"rules":{{}},"n":{n}}}"#));
        let report = t.pass.run(&t.revision(n, &[CONFIG]), &every()).unwrap();
        assert_eq!((report.linted, report.failed), (600, None));
        let starts = t.starts();
        assert_eq!(starts.iter().filter(|(kind, _)| kind == "debug").count(), 1);
        let lints = lints(&starts);
        if n == 1 {
            assert_eq!(lints[0].len(), 16);
        }
        assert!(lints.iter().all(|files| files.len() <= 256));
        assert!(lints.len() <= 19, "{} starts", lints.len());
        let mut files: Vec<_> = lints.into_iter().flatten().cloned().collect();
        files.sort();
        assert_eq!(files, t.names, "each file once");
        assert_eq!(t.outcome(LintOutcome::Pass), t.names);
    }
}

#[test]
fn with_a_plugin_no_part_grows() {
    for config in [
        r#"{"jsPlugins":["./p.js"]}"#,
        r#"{"jsPlugins":[{"name":"p","specifier":"./p.js"}]}"#,
        r#"{"overrides":[{"files":["*"],"jsPlugins":["./p.js"]}]}"#,
    ] {
        let mut t = Tree::new(100, &["p.js"]);
        t.write(CONFIG, config);
        let report = t.pass.run(&t.revision(1, &[CONFIG]), &every()).unwrap();
        assert_eq!((report.linted, report.failed), (101, None), "{config}");
        let starts = t.starts();
        let sizes: Vec<_> = lints(&starts).iter().map(|files| files.len()).collect();
        assert_eq!(sizes, [16, 16, 16, 16, 16, 16, 5], "{config}");
    }
}

#[test]
fn a_file_that_hangs_or_ends_the_tool_costs_only_its_small_part() {
    // The second one that crashes lies far behind the first, in a grown part.
    for odd in [&["hang.js"][..], &["crash.js", "zcrash.js"][..]] {
        let mut t = Tree::new(300, odd);
        let report = t.pass.run(&t.revision(1, &[CONFIG]), &every()).unwrap();
        assert_eq!((&report.failed, &report.off), (&None, &None));
        let unknown = t.outcome(LintOutcome::Unknown);
        assert!(odd.iter().all(|bad| unknown.iter().any(|p| p == bad)));
        assert!(unknown.len() <= 16 * odd.len(), "{unknown:?}");
        let passed = t.outcome(LintOutcome::Pass).len();
        assert_eq!(passed + unknown.len(), t.names.len());
        // Large parts, also after the bad one.
        assert!(lints(&t.starts()).iter().any(|files| files.len() > 16));
    }
}

#[test]
fn a_config_or_ignore_file_moved_after_the_listing_leaves_no_result() {
    // Between two parts, then while a large one runs.
    for name in [CONFIG, ".eslintignore"] {
        for during in [false, true] {
            let mut t = Tree::new(200, &[]);
            let (rev, root) = (t.revision(1, &[CONFIG]), t.dir.path().join("repo"));
            let moved = r#"{"rules":{"no-debugger":"off"}}"#;
            let mut parts = 0;
            let report = t
                .pass
                .run_admitted(
                    &rev,
                    &every(),
                    || false,
                    |_| {
                        parts += 1;
                        if parts == 3 && during {
                            let line = format!("echo '{moved}' > {name}\n");
                            fs::write(root.join("../during"), line).unwrap();
                        } else if parts == 3 {
                            fs::write(root.join(name), moved).unwrap();
                        }
                        Ok::<_, LintGate>(())
                    },
                )
                .unwrap();
            assert!(report.failed.as_ref().unwrap().contains(name));
            assert_eq!(parts, 3);
            let starts = t.starts();
            assert_eq!(lints(&starts).len(), if during { 3 } else { 2 });
            assert!(t.outcome(LintOutcome::Pass).is_empty());
            // The files of the third part have no result under any key.
            let kept = report.linted;
            let answered: usize = lints(&starts)[..2].iter().map(|f| f.len()).sum();
            assert_eq!(kept, answered);
            let rows: i64 = (t.db.lock().unwrap().connection())
                .query_row("SELECT count(*) FROM results", [], |r| r.get(0))
                .unwrap();
            assert_eq!(rows, kept as i64);
            let _ = fs::remove_file(root.join("../during"));
            let mut next = t.revision(2, &[name]);
            if name != CONFIG {
                let blob = blob_hash(&fs::read(root.join(name)).unwrap(), ObjectFormat::Sha1);
                next.files.push((name.into(), blob));
            }
            let report = t.pass.run(&next, &every()).unwrap();
            assert_eq!((report.linted, report.hits), (200, 0));
            assert_eq!(t.outcome(LintOutcome::Pass), t.names);
        }
    }
}

#[test]
fn an_edit_goes_before_the_backlog_and_in_parts_of_today() {
    let mut t = Tree::new(300, &[]);
    let mut parts = 0;
    let report = (t.pass)
        .run_until(&t.revision(1, &[CONFIG]), &every(), || {
            parts += 1;
            parts == 3
        })
        .unwrap();
    assert!(report.interrupted);
    t.starts();
    // One that waited in the backlog and 39 more, among them settled ones.
    let edited: Vec<_> = (0..40).map(|i| format!("f{:03}.js", 299 - i * 7)).collect();
    for name in &edited {
        t.write(name, "2;");
    }
    let names: Vec<_> = edited.iter().map(String::as_str).collect();
    let mut kinds = vec![];
    let rev = t.revision(2, &names);
    let report = t
        .pass
        .run_admitted(
            &rev,
            &every(),
            || false,
            |part| {
                kinds.push(part);
                Ok::<_, LintGate>(())
            },
        )
        .unwrap();
    assert!(!report.interrupted);
    use LintPart::*;
    assert_eq!(kinds[..4], [Edit, Edit, Edit, Backlog]);
    let starts = t.starts();
    let lints = lints(&starts);
    let sizes: Vec<_> = lints.iter().map(|f| f.len()).collect();
    assert_eq!(sizes[..3], [16, 16, 8]);
    let mut first: Vec<_> = lints[..3].iter().copied().flatten().cloned().collect();
    first.sort();
    let mut wanted = edited.clone();
    wanted.sort();
    assert_eq!(first, wanted);
    assert_eq!(t.outcome(LintOutcome::Pass), t.names);
}
