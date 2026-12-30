//! 032-1096. An env file that Git ignores is never sent, so the two sides differ
//! in it for good. That refuses no run: before, nobody saw the difference.
use super::{peer::peer, real::*, *};
use squeal_json::{Value, array, object};
use squeal_remote::{connect::*, lane::*, settings::*};
use squeal_wire::Method;
use std::{fs, sync::Mutex};

mod empty;

/// The remote names these files, and answers their hashes from its own tree.
fn body(there: &str) -> String {
    format!(
        r#"
 if(m==='environment')return reply([{{project:'unit',runnerName:'vitest',runnerVersion:'1',adapterVersion:'1',files:['config',{there}],optionalFiles:['.env','.env.local'],resolvedConfig:'c'}}]);
 if(m==='blobs')return reply(Object.fromEntries(a[0].map(p=>[p,p==='config'?'04204c7c9d0e243cb4d1456ba552ab505beb8ea5':[{there}].includes(p)?'other':null])));
 "#
    )
}
struct Local(&'static [&'static str]);
impl Adapter for Local {
    fn call(&self, m: Method, args: Vec<Value>) -> Result<Value> {
        if m != Method::Environment {
            return lifecycle::Here.call(m, args);
        }
        let files: Vec<Value> = self.0.iter().map(|&f| f.into()).collect();
        Ok(array![
            object! {"project"=>"unit","runnerName"=>"vitest","runnerVersion"=>"1","adapterVersion"=>"1",
            "files"=>Value::Array(files),"optionalFiles"=>array![".env",".env.local"],"resolvedConfig"=>"c"}
        ])
    }
    fn run(&self, _: &[Value], _: &RunRequest) -> Result<Value> {
        Err("ran here".into())
    }
}

/// Who has the ignored file, and who plans. Returns what the lane logged.
fn ran(here: &'static [&'static str], there: &str, planning: Planning) -> (Value, Vec<String>) {
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    fs::write(env.root().join(".gitignore"), ".env.local\n").unwrap();
    fs::write(env.root().join("config"), "config\n").unwrap();
    for name in here.iter().filter(|f| **f != "config") {
        fs::write(env.root().join(name), "TOKEN=s3cret\n").unwrap();
    }
    let mut o = peer(&env, &body(there));
    o.config.planning = planning;
    o.local = Arc::new(Local(here));
    let lines = Arc::new(Mutex::new(vec![]));
    let l = lines.clone();
    o.log = Arc::new(move |line| l.lock().unwrap().push(line.to_owned()));
    let lane = Lane::new(o);
    let mut out = Value::Null;
    for id in ["one", "two"] {
        out = lane.run(&[file()], &request(&env, id)).unwrap();
    }
    lane.close().unwrap();
    let lines = lines.lock().unwrap().clone();
    (out, lines)
}

#[test]
fn an_ignored_env_file_on_either_side_refuses_no_run_and_is_told_once() {
    for (here, there, planning) in [
        (&["config", ".env.local"][..], "", Planning::Local),
        (&["config", ".env.local"], "", Planning::Remote),
        (&["config"], "'.env.local'", Planning::Local),
        (&["config"], "'.env.local'", Planning::Remote),
        (&["config", ".env.local"], "'.env.local'", Planning::Local),
        (&["config", ".env.local"], "'.env.local'", Planning::Remote),
    ] {
        let case = format!("{here:?} {there} {planning:?}");
        let (out, lines) = ran(here, there, planning);
        assert_eq!(out["remote"], "box", "{case}: {out} {lines:?}");
        assert_eq!(out["completedFiles"], array![file()], "{case}: {out}");
        // The remote alone names what it has, and here it has nothing to name.
        let silent = planning == Planning::Remote && there.is_empty();
        let told = lines.iter().filter(|l| l.contains(".env.local")).count();
        assert_eq!(told, usize::from(!silent), "{case}: {lines:?}");
        assert!(!lines.iter().any(|l| l.contains("s3cret")), "{case}");
    }
}

/// Git knows this one, so it is sent, and must arrive.
#[test]
fn an_env_file_that_git_knows_still_has_to_be_the_same() {
    let (out, _) = ran(&["config", ".env"], "", Planning::Local);
    assert_eq!(out["notRun"]["kind"], "remote-refused", "{out}");
}
