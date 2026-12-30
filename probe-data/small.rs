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
        if std::env::var_os("ISOLATE").is_some() && name!=".oxlintrc.json" && name!="alias" && name!="was" {
            self.root.parent().unwrap().join("side").join(name)
        } else {self.root.parent().unwrap().join(name)}
    }
    fn pass(&self) -> LintPass<OxlintProvider> {
        let mut options = OxlintOptions::new(
            &self.root,
            self.out("node"),
            std::env::vars_os().collect(),
            self.out("node").parent().unwrap(),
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
if [ "$1" = --import ]; then preload=$2; shift 3; else shift; fi
real() {
  if [ -n "$preload" ]; then "$SQUEAL_NODE" --import "$preload" "$OXBIN" "$@"; else "$SQUEAL_NODE" "$OXBIN" "$@"; fi
}
if [ "$1" != --format ] || [ ! -f "$D/arm" ]; then real "$@"; exit $?; fi
echo "$*" >> "$D/calls"
while [ ! -f "$D/read" ]; do sleep .005; done
real "$@" > "$D/report"
code=$?
echo "$code" > "$D/done"
while [ ! -f "$D/return" ]; do sleep .005; done
cat "$D/report"
exit "$code"
"#;
fn make() -> Tree {
    let t = Tree::new();
    if std::env::var_os("ISOLATE").is_some(){
      fs::create_dir(t.root.parent().unwrap().join("side")).unwrap();
      fs::rename(t.root.parent().unwrap().join("node"),t.out("node")).unwrap();
    }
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
mod round2 {
use super::*;
use std::os::unix::fs::{symlink,MetadataExt};
use std::time::SystemTime;
fn clock() -> i64 { SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_millis() as i64 }
fn fresh_all(t:&Tree, paths:&[&str]) -> Vec<String> {
    let output=std::process::Command::new(std::env::var_os("SQUEAL_NODE").unwrap())
        .arg(std::env::var_os("OXBIN").unwrap()).args(["--format","json","--threads","1","--"]).args(paths).current_dir(&t.root).output().unwrap();
    let v=squeal_json::parse(&String::from_utf8(output.stdout).unwrap()).unwrap();
    assert_eq!(v["number_of_files"].as_i64(),Some(paths.len() as i64),"fresh: {v:?}");
    paths.iter().map(|p| {
        let bad=v["diagnostics"].as_array().unwrap().iter().any(|d| d["filename"].as_str()==Some(*p));
        format!("{}:{}",p,if bad{"fail"}else{"pass"})
    }).collect()
}
fn fd_count() -> usize {
    if !cfg!(target_os="linux"){return 0;}
    fs::read_dir("/proc/self/fd").unwrap().flatten().filter_map(|e|fs::read_link(e.path()).ok()).filter(|p|p.to_string_lossy().contains("inotify")).count()
}
#[derive(Default,Debug)]
struct Count{trials:usize, reads_pass:usize, kept:usize, bad_kept:usize, wrong_resume:usize, same_tick:usize, all_hits:usize}
fn case(kind:&str, delay:u64, after:u64, c:&mut Count, verbose:bool) {
    if std::env::var_os("SECONDTICK").is_some() {
        thread::sleep(Duration::from_millis((1030-clock()%1000) as u64));
    }
    let t=make();
    let mut p=t.pass();
    fs::create_dir(t.root.join("d")).unwrap();
    let cfg=t.root.join(".oxlintrc.json");
    let src=t.root.join("d/a.js");
    let alias=t.out("alias");
    let name=if kind=="parent" {t.out(".oxlintrc.json")} else {t.root.join("d/.oxlintrc.json")};
    fs::write(&src,BAD).unwrap();
    fs::write(t.root.join("note.txt"),"before").unwrap();
    if kind=="hard" {fs::hard_link(&src,&alias).unwrap();}
    if kind=="link" {fs::write(&alias,GOOD).unwrap();}
    if kind=="linkcfg" {fs::write(&alias,DISABLED).unwrap();}
    if kind=="parent" {fs::remove_file(&cfg).unwrap();}
    let g=|args:&[&str]|crate::common::git(&t.root,args);
    if kind=="branch" {
      g(&["add","d/a.js",".oxlintrc.json"]);g(&["commit","-qm","first"]);g(&["branch","initial"]);g(&["checkout","-qb","other"]);
      fs::write(&src,GOOD).unwrap();fs::write(&cfg,DISABLED).unwrap();g(&["commit","-qam","second"]);g(&["checkout","-q","initial"]);
    }
    let extends=t.root.join("rules.json");
    if kind=="extends" {fs::write(&cfg,r#"{"extends":["./rules.json"]}"#).unwrap();fs::write(&extends,ENABLED).unwrap();}
    let plugin=t.root.join("local.mjs");let dep=t.root.join("rules.mjs");
    if ["plugin","import","tsconfig","module","atomic","readtemp"].contains(&kind) {
        fs::write(&cfg,r#"{"jsPlugins":["./local.mjs"],"rules":{"no-debugger":"off","local/d":"error"}}"#).unwrap();
        let prefix=match kind {
          "import"=>{fs::write(&dep,"export default true;").unwrap();"import active from './rules.mjs';"},
          "atomic"=>"import {readdirSync} from 'node:fs'; const active=!readdirSync('.').some(p=>p.startsWith('note.txt.tmp.'));",
          "readtemp"=>"import {readFileSync,existsSync} from 'node:fs';const active=!existsSync('note.txt.tmp.1') || readFileSync('note.txt.tmp.1','utf8')!=='save';",
          "tsconfig"=>"import {existsSync} from 'node:fs'; const active=!existsSync('tsconfig.json');",
          "module"=>{fs::write(t.root.join("kind.js"),"globalThis.isCjs=typeof module!=='undefined';").unwrap();"import './kind.js'; const active=globalThis.isCjs;"},
          _=>"const active=true;"
        };
        fs::write(&plugin,format!("{prefix} {}",r#"export default {meta:{name:'local'},rules:{d:{create(context){return {DebuggerStatement(node){if(active) context.report({node,message:'no debugger'});}};}}}};"#)).unwrap();
    }
    let jscfg=r#"{"jsPlugins":["./local.mjs"],"rules":{"no-debugger":"off","local/d":"error"}}"#;
    if matches!(kind,"swapjs"|"obj"|"nestedjs"|"extendedjs"|"overridesjs") {
        fs::write(&plugin,"import{existsSync}from 'node:fs';export default {meta:{name:'local'},rules:{d:{create(context){return {DebuggerStatement(node){if(!existsSync('tsconfig.json')) context.report({node,message:'no debugger'});}};}}}};").unwrap();
        match kind {
            "obj"=>fs::write(&name,r#"{"jsPlugins":[{"name":"local","specifier":"../local.mjs"}],"rules":{"no-debugger":"off","local/d":"error"}}"#).unwrap(),
            "nestedjs"=>fs::write(&name,jscfg.replace("./local","../local")).unwrap(),
            "extendedjs"=>{fs::write(&cfg,r#"{"extends":["./rules.json"]}"#).unwrap();fs::write(&extends,jscfg).unwrap();},
            "overridesjs"=>fs::write(&cfg,r#"{"overrides":[{"files":["**/*.js"],"jsPlugins":["./local.mjs"],"rules":{"no-debugger":"off","local/d":"error"}}]}"#).unwrap(),
            _=>(),
        }
    }
    if kind=="cycle" {
        fs::write(&cfg,r#"{"plugins":["import"],"rules":{"import/no-cycle":"error"}}"#).unwrap();
        fs::write(&src,"import './other.js'; export const a=1;").unwrap();
        fs::write(t.root.join("d/other.js"),"import './a.js'; export const b=2;").unwrap();
    }
    let original=fs::read(&plugin).ok();
    let coarse=SystemTime::UNIX_EPOCH+Duration::from_secs(1700000000);
    let stamp=|at| fs::OpenOptions::new().write(true).open(&src).unwrap().set_modified(at).unwrap();
    if kind=="coarse" {stamp(coarse);}
    let mtime=fs::metadata(&src).unwrap().modified().unwrap();
    thread::sleep(Duration::from_millis(55));
    let paths=["b.js","c.js","d/a.js"];
    let policy=LintPolicy{enabled:true,include:paths.iter().map(|s|s.to_string()).collect(),..Default::default()};
    let rev=|n|{
        let mut files=paths.to_vec(); for q in ["rules.json","local.mjs","rules.mjs","kind.js","d/other.js","d/.oxlintrc.json"]{if t.root.join(q).exists(){files.push(q);}} if cfg.exists(){files.push(".oxlintrc.json");}
        LintRevision{revision:n,now:clock(),files:files.into_iter().map(|path|(path.to_string(),blob_hash(&fs::read(t.root.join(path)).unwrap(), ObjectFormat::Sha1))).collect(),changes:vec![(n,"d/a.js".into()),(n,"note.txt".into())],..Default::default()}
    };
    let revision=rev(1);
    let show=|label:&str| {let a=fs::metadata(&src).unwrap();eprintln!("STAMP {kind} {label} wall={} inode={} ctime={}.{} mtime={}.{}",clock(),a.ino(),a.ctime(),a.ctime_nsec(),a.mtime(),a.mtime_nsec());};
    if verbose{show("before");}
    let before=fd_count();
    fs::write(t.out("arm"),"").unwrap();
    thread::scope(|s| {
        let call=s.spawn(|| p.run_until(&revision,&policy,||t.db.stale()));
        wait_for(&t,"calls");
        let during=fd_count();
        thread::sleep(Duration::from_micros(delay));
        match kind {
            "atomic"|"readtemp"=>fs::write(t.root.join("note.txt.tmp.1"),"save").unwrap(),
            "appear"|"parent" => fs::write(&name,DISABLED).unwrap(),
            "swapjs"=>{fs::write(&cfg,jscfg).unwrap(); fs::write(t.root.join("tsconfig.json"),"{}").unwrap();},
            "cycle"=>fs::write(t.root.join("d/other.js"),"export const b=2;").unwrap(),
            "config"=> fs::write(&cfg,DISABLED).unwrap(),
            "extends"=>fs::write(&extends,DISABLED).unwrap(),
            "branch"=>g(&["checkout","-q","other"]),
            "plugin"=>fs::write(&plugin,String::from_utf8_lossy(original.as_ref().unwrap()).replace("active=true","active=false")).unwrap(),
            "import"=>fs::write(&dep,"export default false;").unwrap(),
            "module"|"package"=>fs::write(t.root.join("package.json"),r#"{"type":"module"}"#).unwrap(),
            "tsconfig"|"tsnative"|"nestedjs"|"obj"|"extendedjs"|"overridesjs"=>fs::write(t.root.join("tsconfig.json"),"{}").unwrap(),
            ".gitignore"|".ignore"|".eslintignore"|"d/.eslintignore"|"d/.gitignore"|"d/.ignore"=>fs::write(t.root.join(kind),"d/a.js\n").unwrap(),
            "folder"=> {fs::rename(t.root.join("d"),&alias).unwrap();fs::create_dir(t.root.join("d")).unwrap();fs::write(&src,GOOD).unwrap();},
            "link"=> {fs::rename(&src,t.out("was")).unwrap(); symlink(&alias,&src).unwrap();},
            "linkcfg"=> {fs::rename(&cfg,t.out("was")).unwrap(); symlink(&alias,&cfg).unwrap();},
            "hard"=> fs::write(&alias,GOOD).unwrap(),
            "unrelated"=> fs::write(t.root.join("note.txt"),"else").unwrap(),
            "tick"=> {
                let mut same=false;
                for _ in 0..50 {
                    fs::write(&src,BAD).unwrap(); let a=fs::metadata(&src).unwrap();
                    fs::write(&src,GOOD).unwrap(); let b=fs::metadata(&src).unwrap();
                    if (a.ctime(),a.ctime_nsec())==(b.ctime(),b.ctime_nsec()) {same=true;break;}
                }
                if same {c.same_tick+=1;}
            },
            "utime"|"source"|"coarse"=>fs::write(&src,GOOD).unwrap(),
            _=>unreachable!(),
        }
        if verbose{show("during");}if !matches!(kind,"atomic"|"readtemp"){fs::write(t.root.join("note.txt"),"during").unwrap();}
        t.db.shared.generation.fetch_add(1,Ordering::AcqRel);
        fs::write(t.out("read"),"").unwrap();
        wait_for(&t,"done");
        let report=fs::read_to_string(t.out("report")).unwrap();
        if let Ok(v)=squeal_json::parse(&report) {if v["diagnostics"].as_array().unwrap().is_empty(){c.reads_pass+=1;}}
        thread::sleep(Duration::from_micros(after));
        match kind {
            "atomic"|"readtemp"=>fs::rename(t.root.join("note.txt.tmp.1"),t.root.join("note.txt")).unwrap(),
            "appear"|"parent"=>fs::remove_file(&name).unwrap(),
            "swapjs"=>{fs::write(&cfg,ENABLED).unwrap(); fs::remove_file(t.root.join("tsconfig.json")).unwrap();},
            "cycle"=>fs::write(t.root.join("d/other.js"),"import './a.js'; export const b=2;").unwrap(),
            "config"=>fs::write(&cfg,ENABLED).unwrap(),
            "extends"=>fs::write(&extends,ENABLED).unwrap(),
            "branch"=>g(&["checkout","-q","initial"]),
            "plugin"=>fs::write(&plugin,original.as_ref().unwrap()).unwrap(),
            "import"=>fs::write(&dep,"export default true;").unwrap(),
            "module"|"package"=>fs::remove_file(t.root.join("package.json")).unwrap(),
            "tsconfig"|"tsnative"|"nestedjs"|"obj"|"extendedjs"|"overridesjs"=>fs::remove_file(t.root.join("tsconfig.json")).unwrap(),
            ".gitignore"|".ignore"|".eslintignore"|"d/.eslintignore"|"d/.gitignore"|"d/.ignore"=>fs::remove_file(t.root.join(kind)).unwrap(),
            "folder"=> {fs::remove_file(&src).unwrap();fs::remove_dir(t.root.join("d")).unwrap();fs::rename(&alias,t.root.join("d")).unwrap();},
            "link"=>fs::rename(t.out("was"),&src).unwrap(),
            "linkcfg"=>fs::rename(t.out("was"),&cfg).unwrap(),
            "hard"=>fs::write(&alias,BAD).unwrap(),
            "unrelated"=>(),
            "coarse"|"utime"=> {fs::write(&src,BAD).unwrap();stamp(mtime);assert_eq!(fs::metadata(&src).unwrap().modified().unwrap(),mtime);},
            _=>fs::write(&src,BAD).unwrap(),
        }
        t.db.shared.generation.fetch_add(1,Ordering::AcqRel);
        if verbose{show("after");}fs::remove_file(t.out("arm")).unwrap();fs::write(t.out("return"),"").unwrap();
        let result=call.join().unwrap();assert!(result.is_err(),"{result:?}");
        if verbose {eprintln!("{kind} fd={before}/{during}/{} report={report}",fd_count());}
    });
    assert!(!t.db.broken.load(Ordering::Acquire)); t.next();
    let kept=t.rows("SELECT c.path||':'||r.outcome FROM results r JOIN checks c ON c.id=r.check_id ORDER BY 1");
    let r=p.run(&rev(3),&policy).unwrap();
    let actual=t.rows("SELECT c.path||':'||s.outcome FROM states s JOIN checks c ON s.check_id=c.id ORDER BY 1");
    let wanted=fresh_all(&t,&paths);
    if c.trials==0 {eprintln!("FIRST {kind}: fd_before={before} kept={kept:?} actual={actual:?} fresh={wanted:?}");}
    if verbose {eprintln!("CASE {kind}: kept={kept:?} hits={} actual={actual:?} fresh={wanted:?}",r.hits);}
    if matches!(kind,"obj"|"nestedjs"|"extendedjs"|"overridesjs"|"swapjs"|"cycle"|"tsconfig"|"module"|"atomic") {assert!(kept.is_empty(),"unexpected retention {kind}: {kept:?}");}
    c.trials+=1;c.kept+=kept.len(); c.bad_kept+=kept.iter().filter(|k|!wanted.contains(k)).count();
    c.wrong_resume+=usize::from(actual!=wanted);c.all_hits+=usize::from(r.hits==3);
}
macro_rules! example {($test:ident,$kind:expr)=> {#[test]fn $test(){let mut c=Count::default();case($kind,3000,3500,&mut c,true);eprintln!("EXTRA {} {c:?}",$kind);assert_eq!((c.bad_kept,c.wrong_resume),(0,0));}}}
#[test]
fn classifier(){
    use squeal_lint::provider::{LintProvider,LintFile};
    let mut bad=vec![];
    for variant in ["root","extend","package","package-name","nested","obj_nested","obj_root","override","override_obj","nested_override","nested_obj_override","nested_without_root","extended-object","jsonc","oxlint.config.ts","oxlint.config.mts","oxlint.config.cts","oxlint.config.js","oxlint.config.mjs","oxlint.config.cjs","vite.config.ts","VP_VERSION","category","plugins_import","plugin_name","project_opts","env_opts","preload","above","native"] {
        let t=make(); let r=&t.root; fs::create_dir(r.join("d")).unwrap();
        let put=|name:&str,text:&str|fs::write(r.join(name),text).unwrap();
        put("d/a.js",BAD);
        let plugin=r#"export default {meta:{name:'local'},rules:{d:{create(context){return {DebuggerStatement(node){context.report({node,message:'sample rule'});}};}}}};"#;
        put("local.mjs",plugin);
        let mut options = OxlintOptions::new(r, std::env::var_os("SQUEAL_NODE").unwrap(), std::env::vars_os().collect(),t.out("node").parent().unwrap());
        options.env.remove(std::ffi::OsStr::new("VP_VERSION"));
        let root=".oxlintrc.json";
        let folder="d/.oxlintrc.json";
        let path=if variant.contains("nested"){"../local.mjs"}else if variant=="package"{"../../local.mjs"}else{"./local.mjs"};
        let plugin_ref=if variant.contains("obj"){format!(r#"{{"name":"local","specifier":"{path}"}}"#)}else{format!(r#""{path}""#)};
        let config=format!(r#"{{"jsPlugins":[{plugin_ref}],"rules":{{"no-debugger":"off","local/d":"error"}}}}"#);
        let override_cfg=format!(r#"{{"overrides":[{{"files":["**/*.js"],{}}}]}}"#,&config[1..config.len()-1]);
        put(root,DISABLED);
        match variant {
            "root"|"obj_root"=>put(root,&config),
            "extend"|"extended-object"=>{put(root,r#"{"extends":["./rules.json"]}"#);put("rules.json",&config);},
            "package"|"package-name"=>{fs::create_dir(r.join("node_modules/demo")).unwrap();put("node_modules/demo/base.json",&config);put("node_modules/demo/package.json",r#"{"name":"demo","version":"1.0.0"}"#);put(root,if variant=="package"{r#"{"extends":["./node_modules/demo/base.json"]}"#}else{r#"{"extends":["demo/base.json"]}"#});},
            "nested"|"obj_nested"|"nested_without_root"=>{put(folder,&config);if variant=="nested_without_root"{fs::remove_file(r.join(root)).unwrap();}},
            "override"|"override_obj"=>put(root,&override_cfg),
            "nested_override"|"nested_obj_override"=>put(folder,&override_cfg),
            "jsonc"=>{fs::remove_file(r.join(root)).unwrap();put(".oxlintrc.jsonc",&format!("// a comment\n{config}"));},
            "VP_VERSION"=>{put("vite.config.ts",&format!("export default {{lint:{config}}};"));options.env.insert("VP_VERSION".into(),"1".into());},
            "category"=>put(root,r#"{"categories":{"correctness":"error","suspicious":"error"}}"#),
            "plugins_import"=>put(root,r#"{"plugins":["import"],"rules":{"import/no-cycle":"error"}}"#),
            "plugin_name"=>put(root,r#"{"plugins":["./local.mjs"],"rules":{"local/d":"error"}}"#),
            "project_opts"=>{put("package.json",r#"{"scripts":{"lint":"oxlint --config alternate.json"}}"#);put("alternate.json",&config);},
            "env_opts"=>{options.env.insert("OXLINT_CONFIG".into(),"alternate.json".into());put("alternate.json",&config);},
            "preload"=>{options.env.insert("NODE_OPTIONS".into(),"--import=./setup.mjs".into());put("setup.mjs","import {appendFileSync} from 'node:fs'; appendFileSync('../preload_used',process.argv.slice(2).join(' ')+'\\n');");},
            "above"=>{fs::remove_file(r.join(root)).unwrap();put("../.oxlintrc.json",ENABLED);},
            "native"=>put(root,ENABLED),
            name=>{fs::remove_file(r.join(root)).unwrap();put(name,&format!("export default {config};"));},
        }
        let mut prov=OxlintProvider::new(options);
        let opened=prov.open(ObjectFormat::Sha1);
        if let Err(e)=opened { eprintln!("MATRIX {variant} off={e}");continue; }
        let native=prov.native().is_some();
        let inputs=prov.inputs(&["d/a.js".into()]);
        let whole=inputs.as_ref().ok().and_then(|i|i.get("d/a.js")).map(|i|i.whole_program);
        let lint=prov.lint(&[LintFile{path:"d/a.js".into(),text:BAD.into(),blob:None}]);
        if let Ok(report)=lint {
           let result=format!("{:?}",report.results);
           let saw=result.contains("sample rule");
           let tracked=report.environment.held.contains_key("local.mjs");
           let pre=fs::read_to_string(r.join("../preload_used")).unwrap_or_default().contains("--format");
           eprintln!("MATRIX {variant} native={native} whole={whole:?} js_rule={saw} tracked={tracked} preload={pre} result={:.240}",result);
           if native && saw {bad.push(variant);}
        } else {eprintln!("MATRIX {variant} native={native} error={lint:?}");}
    }
    assert!(bad.is_empty(),"JS rules passed as native: {bad:?}");
}

example!(jslane_object,"obj");example!(jslane_nested,"nestedjs");example!(jslane_extended,"extendedjs");example!(jslane_override,"overridesjs");example!(jslane_flip,"swapjs");
example!(native_cycle,"cycle");example!(native_ignore,"d/.ignore");example!(native_eslint,"d/.eslintignore");example!(native_git,"d/.gitignore");
example!(four_atomic,"atomic");example!(four_readtemp,"readtemp");
example!(extra_git_branch,"branch");example!(extra_extends,"extends");example!(extra_ignore,".ignore");example!(extra_eslintignore,".eslintignore");example!(extra_gitignore,".gitignore");example!(extra_plugin,"plugin");example!(extra_import,"import");example!(extra_module,"module");example!(extra_package,"package");example!(extra_tsnative,"tsnative");example!(extra_tsconfig,"tsconfig");
#[test]fn second_tick(){
    let mut c=Count::default();for k in ["tick","source","appear","folder","hard","hard","unrelated"] {case(k,2000,1200,&mut c,true);}
    eprintln!("TICK {c:?}");assert!(c.same_tick>0);assert_eq!((c.bad_kept,c.wrong_resume),(0,0));
}
#[test]fn named_cases(){
    let mut c=Count::default();for k in ["source","config","appear","folder","link","linkcfg","hard","tick","coarse","utime","unrelated"] {case(k,2000,1200,&mut c,true);}
    eprintln!("NAMED {c:?}");assert_eq!((c.bad_kept,c.wrong_resume),(0,0));
}
#[test]fn parent_config(){let mut c=Count::default();case("parent",1000,1000,&mut c,true);eprintln!("PARENT {c:?}");assert_eq!((c.bad_kept,c.wrong_resume),(0,0));}
#[test]fn random_gates(){
    let mut seed=1209u64;let mut rng=||{seed=seed.wrapping_mul(6364136223846793005).wrapping_add(1);seed>>24};
    let kinds=["source","config","appear","folder","linkcfg","hard","tick","coarse","utime","parent","branch","extends","unrelated"];
    let mut c=Count::default();
    for i in 0..121 {let k=kinds[(rng() as usize)%kinds.len()]; case(k,rng()%18500,rng()%20000,&mut c,false); if i%50==49 {eprintln!("random {c:?}");}}
    eprintln!("RANDOM {c:?}");assert_eq!((c.bad_kept,c.wrong_resume),(0,0));
}
#[test]fn limit(){let mut c=Count::default(); for k in ["unrelated","appear","folder","source","hard","config"] {case(k,1000,1000,&mut c,true);} eprintln!("LIMIT {c:?}"); assert_eq!((c.bad_kept,c.wrong_resume),(0,0));}
const LARGE:&str=r#"#!/bin/sh
D=${0%/*}
if [ "$1" = --import ]; then preload=$2; shift 3; exec "$SQUEAL_NODE" --import "$preload" "$OXBIN" "$@";fi
shift
if [ "$1" != --format ]; then exec "$SQUEAL_NODE" "$OXBIN" "$@";fi
num=$(($# - 5))
echo "$num $*" >> "$D/started"
if [ -f "$D/edited" ]; then
  case "$*" in *f0699.js*) [ -f "$D/again" ] || date +%s%3N > "$D/again" ;; esac
fi
if [ "$num" -eq MATCH_COUNT ] && [ ! -f "$D/interrupted" ]; then
  touch "$D/interrupted"
  case MODE in
    crash) exit 7 ;;
    badedit) sleep .135; exit 7 ;;
    late) sleep 9 ;;
  esac
fi
sleep .135
"$SQUEAL_NODE" "$OXBIN" "$@" > "$D/report-$(wc -l < "$D/started")"
code=$?
cat "$D/report-$(wc -l < "$D/started")"
echo "$num $*" >> "$D/ok"
exit "$code"
"#;
fn bulk(mode:&str){
    let t=make(); let mut p=t.pass();
    let size=std::env::var("WANT_SIZE").unwrap().parse::<usize>().unwrap();
    fs::write(t.out("node"),LARGE.replace("MODE",mode).replace("MATCH_COUNT",&size.to_string())).unwrap();
    let names:Vec<_>=(0..700).map(|i|format!("f{i:04}.js")).collect();
    for (i,n) in names.iter().enumerate(){fs::write(t.root.join(n),if i%17==0 {BAD}else{GOOD}).unwrap();}
    let policy=LintPolicy{enabled:true,include:vec!["f*.js".into()],..Default::default()};
    let rev=|n|LintRevision{revision:n,now:clock(),files:names.iter().map(|name|name.as_str()).chain([".oxlintrc.json"]).map(|path|(path.to_string(),blob_hash(&fs::read(t.root.join(path)).unwrap(), ObjectFormat::Sha1))).collect(),changes:vec![(n,if n==1{".oxlintrc.json".into()}else{"f0699.js".into()})],..Default::default()};
    let listing=|path:&str|fs::read_to_string(t.out(path)).unwrap_or_default();
    let first=rev(1);
    let started=Instant::now();let mut delay=0;
    let report=if mode=="edit"||mode=="badedit" {
        let at=thread::scope(|s| {
            let call=s.spawn(||p.run_until(&first,&policy,||t.db.stale()));
            wait_for(&t,"interrupted");
            fs::write(t.root.join("f0699.js"),BAD).unwrap();let at=clock();
            fs::write(t.out("edited"),"").unwrap(); t.db.shared.generation.fetch_add(1,Ordering::AcqRel);
            let result=call.join().unwrap();assert!(result.is_err(),"{result:?}");t.next();
            eprintln!("INTERRUPT size={size} kept={} starts={} lane_ready_ms={}",t.results().len(),listing("started").lines().count(),clock()-at);
            at
        });
        let r=p.run(&rev(2),&policy).unwrap();
        delay=listing("again").trim().parse::<i64>().unwrap()-at;r
    }else{p.run(&first,&policy).unwrap()};
    let starts=listing("started");let ok=listing("ok");
    let sizes:Vec<_>=starts.lines().map(|l|l.split_whitespace().next().unwrap().parse::<usize>().unwrap()).collect();
    let states=t.rows("SELECT c.path||':'||s.outcome FROM states s JOIN checks c ON c.id=s.check_id ORDER BY 1");
    let valid:std::collections::BTreeSet<_>=ok.lines().flat_map(|l|l.split_whitespace().skip(6)).collect();
    let expected=fresh_all(&t,&names.iter().map(|s|s.as_str()).collect::<Vec<_>>());
    let wrong=states.iter().zip(&expected).filter(|(a,b)|a!=b).count();
    eprintln!("BULK mode={mode} target={size} sizes={sizes:?} ok_calls={} distinct_ok={} actual={} fresh={} mismatches={} delay_ms={delay} total={:?} report={report:?}",ok.lines().count(),valid.len(),states.len(),expected.len(),wrong,started.elapsed());
    assert!(sizes.contains(&size));assert_eq!(valid.len(),700);assert!(names.iter().all(|n|valid.contains(n.as_str())));assert_eq!(states,expected);
    if mode!="edit" {assert_eq!(starts.lines().count(),ok.lines().count()+1);}
}
#[test]fn bulk_failing_edit(){bulk("badedit");}
#[test]fn bulk_crash(){bulk("crash");}
#[test]fn bulk_timeout(){bulk("late");}
#[test]fn bulk_interruption(){for _ in 0..3{bulk("edit");}}

}
}
