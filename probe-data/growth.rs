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
#[test]
fn classifier(){
    use squeal_lint::provider::{LintProvider,LintFile};
    let mut bad=vec![];
    for variant in ["root","extend","package","package-name","nested","obj_nested","obj_root","override","override_obj","nested_override","nested_obj_override","nested_without_root","extended-object","jsonc","oxlint.config.ts","oxlint.config.mts","oxlint.config.cts","oxlint.config.js","oxlint.config.mjs","oxlint.config.cjs","vite.config.ts","vite.config.js","vite.config.mts","vite.config.mjs","oxlint.config.json",".oxlintrc","VP_VERSION","dup_nested","nested_deep","no_cfg","failed_print","unreadable_print","category","plugins_import","plugin_name","project_opts","env_opts","preload","above","native"] {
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
            "no_cfg"=>fs::remove_file(r.join(root)).unwrap(),
            "failed_print"|"unreadable_print"=>{
                let script=r#"#!/bin/sh
case "$*" in *--print-config*) if [ FAULT = unreadable_print ]; then echo '{'; exit 0; fi; "$SQUEAL_NODE" "$@"; exit 7 ;; esac
exec "$SQUEAL_NODE" "$@"
"#;
                fs::write(t.out("node"),script.replace("FAULT",variant)).unwrap();options.node=t.out("node");
            },
            "dup_nested"=>put(folder,&format!(r#"{{"jsPlugins":[],{}}}"#,&config[1..config.len()-1])),
            "nested_deep"=>{put(folder,r#"{"extends":["./more.json"]}"#);put("d/more.json",r#"{"extends":["./rules.json"]}"#);put("d/rules.json",&config);},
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
        let native=prov.starts_anew().is_some();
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
}
}
