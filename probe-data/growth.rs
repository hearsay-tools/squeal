//! 032-1209 independent cold-backlog and edit probes.
use super::*;
use squeal_keys::files::blob_hash;
use squeal_lint::{
    core::LintTool,
    pass::{LintPass, LintPassOptions, LintPolicy, LintRevision},
    provider::oxlint::{OxlintOptions, OxlintProvider},
};
use std::{fs, os::unix::fs::PermissionsExt, path::Path};

const TOOL:&str="";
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
    fn next(&self) {
        let now = self.db.shared.generation.load(Ordering::Acquire);
        self.db.active.store(now, Ordering::Release);
    }
}
mod review1209 {
use super::*;
const ENABLED: &str = r#"{"rules":{"no-debugger":"error"}}"#;
const DISABLED: &str = r#"{"rules":{"no-debugger":"off"}}"#;
const BAD: &str = "debugger;";
const GOOD: &str = "export default 3;";
const WRAP:&str="";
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
fn wait_for(t:&Tree, name:&str) {
    let by=Instant::now()+Duration::from_secs(8);
    while !t.out(name).exists(){assert!(Instant::now() < by, "no {name}"); thread::sleep(Duration::from_millis(5));}
}
mod round2 {
use super::*;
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
const LARGE:&str=r#"#!/bin/sh
D=${0%/*}
real() {
  if [ -n "$preload" ]; then "$SQUEAL_NODE" --import "$preload" "$OXBIN" "$@"; else "$SQUEAL_NODE" "$OXBIN" "$@"; fi
}
if [ "$1" = --import ]; then preload=$2; shift 3; else shift; fi
if [ "$1" != --format ]; then real "$@"; exit $?; fi
num=$(($# - 5))
echo "$num $*" >> "$D/started"
if [ -f "$D/edited" ]; then
  case "$*" in *f0699.js*) [ -f "$D/again" ] || date +%s%3N > "$D/again" ;; esac
fi
case MODE in
  strikes|combo|unreadable) if [ ! -f "$D/unreadable" ]; then chmod 000 f0300.js; touch "$D/unreadable"; fi ;;
esac
case MODE in
  strikes) case "$*" in *f0304.js*|*f0305.js*|*f0321.js*) echo "$num $6 ${21}" >> "$D/failed"; exit 7 ;; esac ;;
  jitter) case "$*" in *f0080.js*|*f0095.js*|*f0110.js*) echo "$num $6 ${21}" >> "$D/failed"; exit 7 ;; esac ;;
  hang) case "$*" in *f0305.js*) sleep 9; exit 7 ;; esac ;;
  permanent|combo) case "$*" in *f0305.js*) echo "fault at f0305.js" >&2; exit 7 ;; esac ;;
esac
if [ "$num" -eq MATCH_COUNT ] && [ ! -f "$D/interrupted" ]; then
  touch "$D/interrupted"
  case MODE in
    crash) exit 7 ;;
    badedit) sleep .135; exit 7 ;;
    late) sleep 9 ;;
    flip) while [ ! -f "$D/edited" ]; do sleep .005; done ;;
  esac
fi
case MODE in
 flip) if [ -z "$preload" ]; then sleep .135; fi ;;
 jitter) if [ "$num" -eq 32 ]; then sleep .335; else sleep .135; fi ;;
 *) sleep .135 ;;
esac
real "$@" > "$D/report"
code=$?
cat "$D/report"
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
    let interrupted=matches!(mode,"edit"|"badedit"|"flip");
    let unreadable=matches!(mode,"unreadable"|"combo"|"strikes");
    let permanent=matches!(mode,"permanent"|"combo"|"hang");
    if unreadable { fs::write(t.root.join("f0290.js"),"let = (;\n").unwrap(); }
    if mode=="flip" {
        fs::write(t.root.join("local.mjs"),r#"export default {meta:{name:'local'},rules:{d:{create(context){return {DebuggerStatement(node){context.report({node,message:'sample rule'});}};}}}};"#).unwrap();
    }
    let rev=|n|{
        let mut paths=names.iter().map(|name|name.as_str()).collect::<Vec<_>>();
        paths.push(".oxlintrc.json");if mode=="flip"{paths.push("local.mjs");}
        LintRevision{revision:n,now:clock(),files:paths.into_iter().map(|path|(path.to_string(),blob_hash(&fs::read(t.root.join(path)).unwrap(), ObjectFormat::Sha1))).collect(),changes:vec![(n,if n==1||mode=="flip"{".oxlintrc.json".into()}else{"f0699.js".into()})],..Default::default()}
    };
    let listing=|path:&str|fs::read_to_string(t.out(path)).unwrap_or_default();
    let first=rev(1);
    let started=Instant::now();let mut delay=0;
    let mut before=0;
    let report=if interrupted {
        let at=thread::scope(|s| {
            let call=s.spawn(||p.run_until(&first,&policy,||t.db.stale()));
            wait_for(&t,"interrupted");
            if mode=="flip" {fs::write(t.root.join(".oxlintrc.json"),r#"{"jsPlugins":["./local.mjs"],"rules":{"no-debugger":"off","local/d":"error"}}"#).unwrap();}
            else {fs::write(t.root.join("f0699.js"),BAD).unwrap();}
            let at=clock();t.db.shared.generation.fetch_add(1,Ordering::AcqRel);fs::write(t.out("edited"),"").unwrap();
            let result=call.join().unwrap();let ready=clock();assert!(result.is_err(),"{result:?}");t.next();
            let starts=listing("started");before=starts.lines().count();
            let paths=starts.lines().last().unwrap().split_whitespace().skip(6).collect::<Vec<_>>();
            let stored=t.results();let judged=t.rows("SELECT c.path FROM states s JOIN checks c ON c.id=s.check_id WHERE s.outcome<>'pending' ORDER BY 1");
            let kept=paths.iter().filter(|n|stored.iter().chain(&judged).any(|s|s.as_str()==**n)).count();
            eprintln!("INTERRUPT mode={mode} size={size} interrupted_kept={kept} rows={} judged={} starts={before} lane_ready_ms={} plugin_read={}",stored.len(),judged.len(),ready-at,listing("report").contains("sample rule"));
            assert_eq!(paths.len(),size);assert_eq!(kept,0);
            if mode=="flip"{assert!(listing("report").contains("sample rule"));}
            at
        });
        let r=p.run(&rev(2),&policy).unwrap();
        if mode!="flip" {delay=listing("again").trim().parse::<i64>().unwrap()-at;}
        r
    }else{p.run(&first,&policy).unwrap()};
    let starts=listing("started");let ok=listing("ok");
    let sizes:Vec<_>=starts.lines().map(|l|l.split_whitespace().next().unwrap().parse::<usize>().unwrap()).collect();
    let states=t.rows("SELECT c.path||':'||s.outcome FROM states s JOIN checks c ON c.id=s.check_id ORDER BY 1");
    let valid:std::collections::BTreeSet<_>=ok.lines().flat_map(|l|l.split_whitespace().skip(6)).collect();
    if unreadable {fs::set_permissions(t.root.join("f0300.js"),fs::Permissions::from_mode(0o600)).unwrap();}
    let expected=fresh_all(&t,&names.iter().map(|s|s.as_str()).collect::<Vec<_>>());
    let wrong=states.iter().zip(&expected).filter(|(a,b)|a!=b && !a.ends_with(":unknown")).count();
    let unknown=states.iter().filter(|n|n.ends_with(":unknown")).collect::<Vec<_>>();
    eprintln!("BULK mode={mode} target={size} sizes={sizes:?} ok_calls={} distinct_ok={} actual={} fresh={} mismatches={wrong} unknown={unknown:?} delay_ms={delay} total={:?} report={report:?}",ok.lines().count(),valid.len(),states.len(),expected.len(),started.elapsed());
    if matches!(mode,"strikes"|"jitter") {
        let out=std::path::PathBuf::from(std::env::var_os("RUNNER_TEMP").unwrap());
        fs::write(out.join(format!("rows_{mode}_{size}")),states.join("\n")+"\n").unwrap();
        let pending=states.iter().filter(|n|n.ends_with(":pending")).count();
        eprintln!("FAILURES {mode} size={size} failed(num first 16th)={:?} pending={pending} last_failure={:?} off={:?}",listing("failed"),states[697],report.off);
        assert_eq!(states.len(),700);assert!(report.off.is_none());assert_eq!(pending,0);assert_eq!(wrong,0);return;
    }
    assert_eq!(states.len(),700);assert_eq!(wrong,0);
    for (n,state) in names.iter().zip(&states){assert!(state.starts_with(n));if !state.ends_with(":unknown"){assert!(valid.contains(n.as_str()),"not linted {n}");}}
    if mode=="flip" { assert!(sizes[before..].iter().all(|n|*n<=16)); }
    if matches!(mode,"badedit"|"edit") {
        assert_eq!(sizes[before],1);assert!(starts.lines().nth(before).unwrap().ends_with("f0699.js"));
        let retried=starts.lines().skip(before).flat_map(|l|l.split_whitespace().skip(6)).collect::<std::collections::BTreeSet<_>>();
        assert!(starts.lines().nth(before-1).unwrap().split_whitespace().skip(6).all(|p|retried.contains(p)));
    }
    if permanent||unreadable {
        if permanent {assert_eq!(states[305],"f0305.js:unknown");}
        if unreadable {assert_eq!(states[300],"f0300.js:unknown");assert_eq!(states[290],"f0290.js:fail");}
        let out=std::path::PathBuf::from(std::env::var_os("RUNNER_TEMP").unwrap());
        fs::write(out.join(format!("rows_{mode}_{size}")),states.join("\n")+"\n").unwrap();
    } else {assert!(sizes.contains(&size));assert_eq!(valid.len(),700);assert_eq!(states,expected);}
}
#[test]fn bulk_failing_edit(){bulk("badedit");}
#[test]fn bulk_crash(){bulk("crash");}
#[test]fn bulk_timeout(){bulk("late");}
#[test]fn bulk_interruption(){for _ in 0..3{bulk("edit");}}
#[test]fn bulk_hang(){bulk("hang");}
#[test]fn bulk_permanent(){bulk("permanent");}
#[test]fn bulk_unreadable(){bulk("unreadable");}
#[test]fn bulk_strikes(){bulk("strikes");}
#[test]fn bulk_jitter(){bulk("jitter");}
#[test]fn bulk_combo(){bulk("combo");}
#[test]fn bulk_flip(){bulk("flip");}

// A real oxlint child in a disposable daemon lane. The wrapper logs requests and
// injects a fault by path, not by whether growth is enabled.
const RUNNER:&str=r#"#!/bin/bash
D=${0%/*}
pre=()
if [[ $1 == --import ]]; then pre=(--import "$2");shift 3;else shift;fi
real(){ "$SQUEAL_NODE" "${pre[@]}" "$OXBIN" "$@"; }
mode=CASE
if [[ $1 == --print-config ]]; then
  if [[ $mode == coldlist ]]; then real "$@"; echo print >> "$D/failed"; exit 7; fi
  real "$@";exit $?
fi
num=$(($# - 5))
if [[ $1 == --debug ]]; then
  echo "D $num $6 ${!#}" >> "$D/log"
  if [[ $mode == alllist || $mode == all || ( $mode == coldlist && -e $D/ran ) ]]; then echo "D $num $6" >> "$D/failed"; exit 7; fi
  if [[ -e $D/ran && $* == *f0034.js* ]]; then
    case $mode in
      omitted) real "$@" | grep -v 'f0034.js'; exit ${PIPESTATUS[0]} ;;
      badlist) echo "D $num $6" >> "$D/failed"; exit 7 ;;
    esac
  fi
  real "$@"; exit $?
fi
if [[ $1 != --format ]]; then real "$@";exit $?;fi
echo "L $num $6 ${!#}" >> "$D/log"
if [[ ! -e $D/ran ]]; then
  touch "$D/ran"
  for n in GONE; do chmod 000 "$n"; done
elif [[ $mode == later ]]; then echo "L $num $6" >> "$D/failed";exit 7;fi
if [[ $mode == all || $mode == alllint ]]; then echo "L $num $6" >> "$D/failed"; exit 7;fi
if [[ $num == 16 && $mode != random ]];then sleep .08;fi
if [[ $* == *f0034.js* ]];then
  case $mode in
    omitted|contradiction|badlist)
      args=(); for f; do [[ $f != f0034.js ]] && args+=("$f"); done
      real "${args[@]}";exit $? ;;
    crash|timeout|short)
      real "$@" > "$D/raw"
      if [[ $mode == short ]];then head -c 120 "$D/raw";else head -c $(($(wc -c < "$D/raw") / 2)) "$D/raw";fi
      echo "L $num $6" >> "$D/failed"
      case $mode in crash) kill -9 $$ ;; timeout) sleep 9;; short) exit 0;; esac ;;
    changed) real "$@"; code=$?; echo "export default 5;" > f0034.js; exit $code ;;
  esac
fi
for n in FAULT; do if [[ " $* " == *" $n "* ]];then echo "L $num $6" >> "$D/failed";exit 7;fi;done
real "$@"
"#;
fn run_case(mode:&str,seed:u64){
    let t=make(); let mut p=t.pass();
    let side=std::env::var("SIDE").unwrap();
    let mut x=seed+1209; let mut pick=|n:usize| {x=x.wrapping_mul(2862933555777941757).wrapping_add(3037000493);((x>>24) as usize)%n};
    let random=mode=="random";
    let count=if random {66+pick(145)}else{129};
    let names:Vec<_>=(0..count).map(|i|format!("f{i:04}.js")).collect();
    let mut gone=vec![]; let mut faults=vec![];
    for (i,n) in names.iter().enumerate(){
        let text=if random{match pick(14){0=>"const bad = ;",1..=4=>BAD,5=>"const unused = 3;",_=>GOOD}}else if i%17==0 {BAD}else{GOOD};
        fs::write(t.root.join(n),text).unwrap();
        if random && i>=16 && pick(100)<[0,4,10,20,45][seed as usize%5] {gone.push(n.clone());}
    }
    if random {
        for _ in 0..(seed%3) {let j=16+pick(count-16);faults.push(names[j].clone());if pick(3)==0{faults.push(names[j/16*16].clone());}}
    }
    if mode=="reduced" {
        gone.extend(names[32..48].iter().cloned());
        faults.extend([names[16].clone(), names[48].clone()]);
    }
    let script=RUNNER.replace("CASE",mode).replace("GONE",&gone.join(" ")).replace("FAULT",&faults.join(" "));
    fs::write(t.out("node"),script).unwrap();
    let policy=LintPolicy{enabled:true,include:vec!["f*.js".into()],..Default::default()};
    let mut rev=LintRevision{revision:1,now:clock(),files:names.iter().map(|name|name.as_str()).chain([".oxlintrc.json"]).map(|path|(path.to_string(),blob_hash(&fs::read(t.root.join(path)).unwrap(), ObjectFormat::Sha1))).collect(),changes:vec![(1,".oxlintrc.json".into())],..Default::default()};
    let paths=names.iter().map(|s|s.as_str()).collect::<Vec<_>>();
    let expected=fresh_all(&t,&paths);
    let listing=|path:&str|fs::read_to_string(t.out(path)).unwrap_or_default();
    let stop=matches!(mode,"alllint"|"alllist"|"all"|"coldlist"|"later");
    let mut passes=0;let mut parts=0;let mut off=String::new();
    for i in 0..if stop {6}else if random {25}else{1} {
        let mut left:usize=if random && seed%4==0 {2+pick(5)}else if mode=="coldlist"&&i==0{1}else{500};
        let report=p.run_until(&rev,&policy,||{parts+=1;assert!(parts<450);left-=1;left==0}).unwrap();
        passes+=1;
        if stop {eprintln!("SHUT {side} {mode} i={i} failed={:?} off={:?} called={:?}",report.failed,report.off,listing("failed"));}
        if let Some(reason)=report.off {off=reason;break;}
        if !report.interrupted&&!stop{break;}
        rev.changes.clear();
    }
    let states=t.rows("SELECT c.path||':'||s.outcome FROM states s JOIN checks c ON c.id=s.check_id ORDER BY 1");
    let all=t.rows("SELECT c.path||':'||s.outcome||':'||coalesce(s.judged_fingerprint,'-')||':'||coalesce(s.reason,'') FROM states s JOIN checks c ON c.id=s.check_id ORDER BY 1");
    let wrong=states.iter().zip(&expected).filter(|(a,b)|a!=b && !a.ends_with(":unknown") && !a.ends_with(":pending")).collect::<Vec<_>>();
    let unknown=states.iter().filter(|n|n.ends_with(":unknown")).count();let pending=states.iter().filter(|n|n.ends_with(":pending")).count();
    let log=listing("log");let failed=listing("failed");
    let large=log.lines().filter(|s|s.starts_with("L ")&&s.split_whitespace().nth(1).unwrap().parse::<usize>().unwrap()>16).count();
    // A trial can have <=16 arguments after unreadable paths have been removed.
    // In these two modes compare state and shutdown, and independently exercise
    // two counted strikes + one uncounted trial under reduced names.
    let small=if random||mode=="reduced" {vec![]} else {failed.lines().filter(|s|s.split_whitespace().nth(1).is_none_or(|x|x.parse::<usize>().unwrap()<=16)).collect::<Vec<_>>()};
    let file=std::path::PathBuf::from(std::env::var_os("RUNNER_TEMP").unwrap()).join(format!("cases_{side}"));fs::create_dir_all(&file).unwrap();
    fs::write(file.join(format!("{mode}_{seed}")),format!("off={off} small={small:?}\n{}\n",all.join("\n"))).unwrap();
    eprintln!("REPAIR {side} {mode} {seed} n={count} passes={passes} parts={parts} large={large} rows={} unknown={unknown} pending={pending} wrong={} off={off:?} faults={faults:?} gone={} calls={:?} failed={failed:?}",states.len(),wrong.len(),gone.len(),if random && !matches!(seed,4|19){""}else{&log});
    if mode=="reduced" {
        assert_eq!(unknown,48);assert_eq!(pending,0);assert!(off.is_empty());
        assert_eq!(failed.matches("L 16 f0016.js").count(),if side=="head"{2}else{1});
        assert!(failed.contains("L 16 f0048.js"));
    }
    if stop {return;}
    eprintln!("CHECK {side} {mode} {seed} f0034={:?} wrong={wrong:?}",states.get(34));
    if mode!="contradiction" {assert!(wrong.is_empty());}
    assert!(off.is_empty());assert_eq!(states.len(),count);assert_eq!(pending,0);
}
#[test]fn partial(){for mode in ["reduced","omitted","badlist","changed","contradiction","short","crash","timeout"] {run_case(mode,0);}}
#[test]fn shutdown(){for mode in ["alllint","later","alllist","all","coldlist"] {run_case(mode,0);}}
#[test]fn random_trees(){for seed in 0..64 {run_case("random",seed);}}

}
}
