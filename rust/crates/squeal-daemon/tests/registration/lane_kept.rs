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

mod review1209 {
use super::*;
use squeal_lint::{store::{Consumer as Client,LintTx},surface::{register_lint,tell_lint}};
const ENABLED: &str = r#"{"rules":{"no-debugger":"error"}}"#;
const DISABLED: &str = r#"{"rules":{"no-debugger":"off"}}"#;
const BAD: &str = "debugger;";
const GOOD: &str = "export default 3;";
const WRAP: &str = r#"#!/bin/sh
D=${0%/*}
if [ "$1" = --import ]; then preload=$2; shift 3; exec "$SQUEAL_NODE" --import "$preload" "$OXBIN" "$@"; fi
shift
if [ "$1" != --format ] || [ ! -f "$D/arm" ]; then exec "$SQUEAL_NODE" "$OXBIN" "$@"; fi
echo "$*" >> "$D/calls"
while [ ! -f "$D/read" ]; do sleep .005; done
"$SQUEAL_NODE" "$OXBIN" "$@" > "$D/report"
code=$?
echo "$code" > "$D/done"
while [ ! -f "$D/return" ]; do sleep .005; done
cat "$D/report"
exit "$code"
"#;
fn make() -> Tree {
    let t = Tree::new();
    fs::rename(t.root.join("node_modules/oxlint"), t.out("dummy")).unwrap();
    let package=Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/oxlint").canonicalize().unwrap();
    std::os::unix::fs::symlink(package,t.root.join("node_modules/oxlint")).unwrap();
    fs::write(t.out("node"), WRAP).unwrap();
    fs::write(t.root.join(".oxlintrc.json"), ENABLED).unwrap();
    for p in ["a.js", "b.js", "c.js"] { fs::write(t.root.join(p),GOOD).unwrap(); }
    t
}
fn fresh(t:&Tree) -> String {
    let output=std::process::Command::new(std::env::var_os("SQUEAL_NODE").unwrap())
        .arg(std::env::var_os("OXBIN").unwrap()).args(["--format","json","--threads","1","--","a.js"]).current_dir(&t.root).output().unwrap();
    let v=squeal_json::parse(&String::from_utf8(output.stdout).unwrap()).unwrap();
    assert_eq!(v["number_of_files"].as_i64(),Some(1));
    if v["diagnostics"].as_array().unwrap().is_empty(){"pass".into()} else {"fail".into()}
}
fn wait_for(t:&Tree, name:&str) {
    let by=Instant::now()+Duration::from_secs(8);
    while !t.out(name).exists(){assert!(Instant::now() < by, "no {name}"); thread::sleep(Duration::from_millis(5));}
}
fn gate(t:&Tree, pass:&mut LintPass<OxlintProvider>, n:i64, before:impl FnOnce(), after:impl FnOnce()) {
    for f in ["calls","read","done","return"] { if t.out(f).exists(){fs::remove_file(t.out(f)).unwrap();} }
    fs::write(t.out("arm"),"").unwrap();
    let rev=t.revision(n,"a.js");
    thread::scope(|s| {
        let call=s.spawn(|| pass.run_until(&rev,&policy(),||t.db.stale()));
        wait_for(t,"calls");
        before();
        t.db.shared.generation.fetch_add(1,Ordering::AcqRel);
        fs::write(t.out("read"),"").unwrap();
        wait_for(t,"done");
        eprintln!("call {n}: {}",fs::read_to_string(t.out("report")).unwrap());
        after();
        fs::remove_file(t.out("arm")).unwrap();
        fs::write(t.out("return"),"").unwrap();
        let result=call.join().unwrap();
        assert!(result.is_err(),"{result:?}");
    });
    assert!(!t.db.broken.load(Ordering::Acquire));
    t.next();
}
fn compare(t:&Tree, p:&mut LintPass<OxlintProvider>, n:i64, path:&str, label:&str) {
    let kept=t.rows("SELECT r.outcome FROM results r JOIN checks c ON c.id=r.check_id WHERE c.path='a.js' ORDER BY r.linted_at");
    let r=p.run(&t.revision(n,path),&policy()).unwrap();
    let actual=t.rows("SELECT s.outcome FROM states s JOIN checks c ON s.check_id=c.id WHERE c.path='a.js'");
    let wanted=fresh(t);
    eprintln!("{label}: results before resume={kept:?}, {r:?}, actual={actual:?}, fresh={wanted}");
    assert_eq!(actual,[wanted],"{label}: differs from fresh oxlint");
}
fn edit(config:bool, revert_in_call:bool, label:&str){
    let t=make();
    let mut p=t.pass();
    fs::write(t.root.join("a.js"),BAD).unwrap();
    let (path,a,b)=if config {(".oxlintrc.json",ENABLED,DISABLED)}else{("a.js",BAD,GOOD)};
    let put=|text:&str|fs::write(t.root.join(path),text).unwrap();
    gate(&t,&mut p,1,||put(b),||if revert_in_call {put(a);t.db.shared.generation.fetch_add(1,Ordering::AcqRel);});
    if !revert_in_call {put(a);}
    compare(&t,&mut p,3,path,label);
}
#[test] fn source_aba(){edit(false,true,"source ABA")}
#[test] fn config_aba(){edit(true,true,"config ABA")}
#[test] fn config_still_changed_at_exit(){edit(true,false,"config proof")}
#[test] fn source_still_changed_at_exit(){edit(false,false,"source proof")}
#[test] fn removed_tree(){
    let mut t=make();
    let main=t.root.clone();
    crate::common::git(&main,&["add","."]);
    crate::common::git(&main,&["commit","-qm","initial"]);
    let linked=||crate::common::git(&main,&["worktree","add","--detach","../peer"]);
    linked();
    t.root=t.out("peer");
    let mut p=t.pass();
    gate(&t,&mut p,1,||{},||crate::common::git(&main,&["worktree","remove","--force","../peer"]));
    assert!(!t.root.exists());
    assert!(t.results().is_empty());
    linked();
    fs::write(t.root.join("a.js"),BAD).unwrap();
    compare(&t,&mut p,2,"a.js","removed+recreated");
}
#[test] fn delivery(){
    let t=make();
    let mut p=t.pass();
    compare(&t,&mut p,1,"a.js","baseline");
    let c=|| Client{worktree_id:"root".into(),session_id:"s".into(),agent_id:"a".into()};
    t.db.write(move |tx|register_lint(&LintTx::new(tx),&c(),1100).map(|_|())).unwrap();
    for (n,text,expected) in [(2,BAD,"pass-to-fail"),(4,"export default 4;","fail-to-pass")] {
        fs::write(t.root.join("a.js"),text).unwrap();
        gate(&t,&mut p,n,||fs::write(t.root.join("note.txt"),text).unwrap(),||{});
        t.db.write(move |tx|{assert!(tell_lint(&LintTx::new(tx),&c(),n*1000+100,None)?.is_none());Ok(())}).unwrap();
        compare(&t,&mut p,n+1,"note.txt",expected);
        t.db.write(move |tx|{
            let db=LintTx::new(tx);
            let news=tell_lint(&db,&c(),n*1000+1100,None)?.unwrap();
            eprintln!("delivery {news:?}");
            assert_eq!(news.entries.len(),1);
            assert_eq!(news.entries[0].change.kind.as_str(),expected);
            assert!(tell_lint(&db,&c(),n*1000+1200,None)?.is_none());
            Ok(())
        }).unwrap();
    }
}
}
