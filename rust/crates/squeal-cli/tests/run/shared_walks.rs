//! 032-1082. A worktree answers with the walks of another one at first, and makes
//! its own in the background. A request to run is answered by its own.
use super::{Repo, repairs::until};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[path = "../../../squeal-engine/tests/assembly/pnpm.rs"]
mod pnpm;
mod waits;

/// Leads `./pick.mjs` by a file that no key holds, and in a way that nothing
/// sees which compares the settings. Slowly, where it leads elsewhere.
const CONFIG: &str = "import {readFileSync} from 'node:fs';
 const at=import.meta.dirname;
 export default {plugins:[{name:'late',configResolved(c){
   const alias=c.plugins.find(p=>p.name==='alias'),old=alias.resolveId;
   const next=old?.handler??old;
   alias.resolveId=async function(id,...rest){
    if(id==='./pick.mjs'){
     const to=readFileSync(at+'/node_modules/.pick','utf8');
     const slow=readFileSync(at+'/node_modules/.slow','utf8');
     if(to==='two')await new Promise(done=>setTimeout(done,Number(slow)));
     return at+'/'+to+'.mjs';
    }
    return next?.call(this,id,...rest);
   };
  }}],
  test:{cache:false,include:['*.test.mjs'],maxWorkers:2}};";

fn cli(r: &Repo, at: &Path, args: &[&str]) -> (Option<i32>, String) {
    let mut cmd = r.cmd(env!("CARGO_BIN_EXE_squeal"));
    let out = cmd.current_dir(at).args(args).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout) + String::from_utf8_lossy(&out.stderr);
    (out.status.code(), text.into_owned())
}
/// What the daemons of the clone have said.
fn logs(folder: &Path) -> String {
    let mut all = String::new();
    for entry in fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()) {
        if entry.is_dir() {
            all += &logs(&entry);
        } else if entry.extension().is_some_and(|e| e == "log") {
            all += &fs::read_to_string(entry).unwrap();
        }
    }
    all
}

#[test]
#[ignore = "requires pnpm install"]
fn a_run_of_all_is_answered_by_the_walks_of_this_worktree() {
    fails_by_its_own_walk(&["run", "--all"]);
}
#[test]
#[ignore = "requires pnpm install"]
fn a_run_of_one_file_is_answered_by_the_walk_of_this_worktree() {
    fails_by_its_own_walk(&["run", "tests", "t0.test.mjs"]);
}

/// The test passes with the walk of the first worktree.
fn fails_by_its_own_walk(args: &[&str]) {
    let two = Two::new(2000);
    let (code, text) = two.in_b(&[args, &["--wait", "60000"]].concat());
    let logs = two.logs();
    assert_eq!(code, Some(1), "{text} {logs}");
    assert!(logs.contains("4 taken over from other worktrees"), "{logs}");
}

/// All tests have passed in the first worktree and nothing was asked in the
/// second one, where `t0.test.mjs` leads to `two.mjs` and fails.
struct Two {
    r: Repo,
    b: PathBuf,
}
impl Two {
    fn in_b(&self, args: &[&str]) -> (Option<i32>, String) {
        cli(&self.r, &self.b, args)
    }
    fn logs(&self) -> String {
        logs(&self.r.root.join(".git/squeal"))
    }
    /// `slow`: how many ms the second one needs to make the walk of that test.
    fn new(slow: u32) -> Self {
        let (r, b) = trees(slow);
        Self { r, b }
    }
}
fn trees(slow: u32) -> (Repo, PathBuf) {
    let r = Repo::new();
    r.only_vitest("globals:false", "");
    r.put("vitest.config.mjs", CONFIG);
    r.put("one.mjs", "export default 1;");
    r.put("two.mjs", "export default 0;");
    for n in 0..4 {
        let from = if n == 0 { "./pick.mjs" } else { "./one.mjs" };
        let test = format!(
            "import {{test}} from 'vitest';import v from '{from}';test('t',()=>{{if(!v)throw Error('red')}});"
        );
        r.put(&format!("t{n}.test.mjs"), &test);
    }
    let git = |args: &[&str]| assert!(r.cmd("git").args(args).status().unwrap().success());
    git(&["add", "-A"]);
    let user = ["-c", "user.name=T", "-c", "user.email=t@example.org"];
    git(&[&user[..], &["commit", "-qm", "tests"]].concat());
    let install = |at: &Path, pick: &str| {
        let _ = fs::remove_dir_all(at.join("node_modules"));
        pnpm::install(at);
        fs::write(at.join("node_modules/.pick"), pick).unwrap();
        fs::write(at.join("node_modules/.slow"), slow.to_string()).unwrap();
    };
    install(&r.root, "one");
    let (code, text) = cli(&r, &r.root, &["run", "--all", "--wait", "60000"]);
    assert_eq!(code, Some(0), "{text}");
    let squeal = r.root.join(".git/squeal");
    until(|| logs(&squeal).contains("4 of 4 stored for other worktrees"));
    let at: PathBuf = r.root.with_file_name("b");
    git(&["worktree", "add", "-q", "--detach", at.to_str().unwrap()]);
    install(&at, "two");
    (r, at)
}
