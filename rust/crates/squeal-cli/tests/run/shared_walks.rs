//! 032-1082. A worktree answers with the walks of another one at first, and makes
//! its own in the background. A request to run is answered by its own.
use super::{Repo, repairs::until};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

#[path = "shared_walks/named.rs"]
mod named;
#[path = "../../../squeal-engine/tests/assembly/pnpm.rs"]
mod pnpm;
#[path = "shared_walks/status.rs"]
mod status;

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
     if(to==='two')await new Promise(done=>setTimeout(done,2000));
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

/// The daemon that starts next has the walks of each worktree that asks, and
/// makes none of them again (032-1413). Not now: no mark is believed.
#[cfg(any())]
#[test]
#[ignore = "requires pnpm install"]
fn the_next_daemon_confirms_no_walk_again() {
    let r = Repo::new();
    r.only_vitest("globals:false", "");
    r.put(
        "vitest.config.mjs",
        "export default {test:{cache:false,include:['*.test.mjs'],maxWorkers:2}};",
    );
    r.put("one.mjs", "export default 1;");
    for n in 0..4 {
        let test = "import {test} from 'vitest';import v from './one.mjs';test('t',()=>{if(!v)throw Error('red')});";
        r.put(&format!("t{n}.test.mjs"), test);
    }
    let git = |args: &[&str]| assert!(r.cmd("git").args(args).status().unwrap().success());
    git(&["add", "-A"]);
    let user = ["-c", "user.name=T", "-c", "user.email=t@example.org"];
    git(&[&user[..], &["commit", "-qm", "tests"]].concat());
    let at: PathBuf = r.root.with_file_name("b");
    git(&["worktree", "add", "-q", "--detach", at.to_str().unwrap()]);
    let squeal = r.root.join(".git/squeal");
    let said = |text: &str| logs(&squeal).matches(text).count();
    for (n, at) in [(1, &r.root), (2, &at)] {
        let _ = fs::remove_dir_all(at.join("node_modules"));
        packages(at);
        let (code, text) = cli(&r, at, &["run", "--all", "--wait", "60000"]);
        assert_eq!(code, Some(0), "{text}");
        until(|| said("4 of 4 marked as made here") == n);
    }
    assert_eq!(said("all confirmed here"), 1, "{}", logs(&squeal));
    // The daemon ends with its last worktree.
    for at in [&r.root, &at] {
        let (code, text) = cli(&r, at, &["stop"]);
        assert_eq!(code, Some(0), "{text}");
    }
    for at in [&r.root, &at] {
        let (code, text) = cli(&r, at, &["run", "--all", "--wait", "60000"]);
        assert_eq!(code, Some(0), "{text}");
    }
    let logs = logs(&squeal);
    let known = "4 of those taken over were made here before";
    assert_eq!(logs.matches(known).count(), 2, "{logs}");
    assert_eq!(logs.matches("all confirmed here").count(), 1, "{logs}");
}

/// The same worktree has made the walk, and its daemon ended. What leads the
/// import then is another file, and nothing that we compare tells so.
#[test]
#[ignore = "requires pnpm install"]
fn a_daemon_that_starts_again_asks_where_a_plugin_can_lead_elsewhere() {
    starts_again(CONFIG);
}
#[test]
#[ignore = "requires pnpm install"]
fn a_daemon_that_starts_again_asks_where_a_plugin_of_vitest_can_too() {
    let late = "configureVitest({project,vitest}){
   const c=(project.vite??vitest.vite).config;";
    let config = CONFIG.replace("configResolved(c){", late);
    assert_ne!(config, CONFIG);
    starts_again(&config);
}
fn starts_again(config: &str) {
    let r = picking(config);
    install(&r.root, "one");
    let run = ["run", "--all", "--wait", "60000"];
    let (code, text) = cli(&r, &r.root, &run);
    assert_eq!(code, Some(0), "{text}");
    let squeal = r.root.join(".git/squeal");
    until(|| logs(&squeal).contains("of 4 marked as made here"));
    let one = ["run", "tests", "t0.test.mjs", "--wait", "60000"];
    for ask in [&run[..], &one] {
        let (code, text) = cli(&r, &r.root, &["stop"]);
        assert_eq!(code, Some(0), "{text}");
        fs::write(r.root.join("node_modules/.pick"), "two").unwrap();
        let (code, text) = cli(&r, &r.root, ask);
        assert_eq!(code, Some(1), "{ask:?}: {text} {}", logs(&squeal));
        fs::write(r.root.join("node_modules/.pick"), "one").unwrap();
        let (code, text) = cli(&r, &r.root, &["stop"]);
        assert_eq!(code, Some(0), "{text}");
        let (code, text) = cli(&r, &r.root, &run);
        assert_eq!(code, Some(0), "{text} {}", logs(&squeal));
    }
    let logs = logs(&squeal);
    assert!(logs.contains("4 taken over from other worktrees"), "{logs}");
    assert!(!logs.contains(" 4 of those taken over were"), "{logs}");
}

/// Git ignores what a build and a tool write, so nothing tells the daemon of it.
/// Its runner goes on with what it has read, and the daemon after it must not.
#[test]
#[ignore = "requires pnpm install"]
fn a_daemon_that_starts_again_asks_what_its_runner_did_not_hear_of() {
    let built = "import {one} from './core';import {x} from './types';export const v=one;";
    let strict = r#"{"compilerOptions":{"verbatimModuleSyntax":true}}"#;
    for (late, text, then) in [
        // Takes the place of built.ts, and the test fails with it.
        ("src/built.js", "export const v=2;", None),
        // Loads a module that only types were used of. It is broken afterwards.
        ("dist/tsconfig.json", strict, Some("src/types.ts")),
    ] {
        let r = Repo::new();
        r.only_vitest("globals:false", "");
        for folder in ["src", "dist"] {
            fs::create_dir(r.root.join(folder)).unwrap();
        }
        r.put(".gitignore", "node_modules\nsrc/*.js\ndist/\n");
        r.put(
            "vitest.config.mjs",
            "export default {test:{cache:false,include:['*.test.ts'],maxWorkers:2}};",
        );
        r.put("tsconfig.json", r#"{"extends":"./dist/tsconfig.json"}"#);
        r.put("dist/tsconfig.json", "{}");
        r.put("src/core.ts", "export const one=1;");
        r.put("src/types.ts", "export interface X{a:1}\nexport const x=1;");
        r.put("src/built.ts", built);
        r.put(
            "a.test.ts",
            "import {test,expect} from 'vitest';import {v} from './src/built';test('a',()=>expect(v).toBe(1));",
        );
        r.put("b.test.ts", "import {test} from 'vitest';test('b',()=>{});");
        let git = |args: &[&str]| assert!(r.cmd("git").args(args).status().unwrap().success());
        git(&["add", "-A"]);
        let user = ["-c", "user.name=T", "-c", "user.email=t@example.org"];
        git(&[&user[..], &["commit", "-qm", "tests"]].concat());
        let _ = fs::remove_dir_all(r.root.join("node_modules"));
        packages(&r.root);
        let run = ["run", "--all", "--wait", "60000"];
        let (code, said) = cli(&r, &r.root, &run);
        assert_eq!(code, Some(0), "{said}");
        let squeal = r.root.join(".git/squeal");
        until(|| logs(&squeal).contains("of 2 marked as made here"));
        r.put(late, text);
        std::thread::sleep(Duration::from_millis(500));
        r.put("src/core.ts", "export const one=1;// edited");
        r.put("src/more.ts", "export const more=1;");
        // The runner that is there answers as before: nothing told it.
        let (_, said) = cli(&r, &r.root, &["status", "--wait", "60000", "src/core.ts"]);
        let marked = || logs(&squeal).matches("marked as made here").count();
        let end = Instant::now() + Duration::from_secs(90);
        while marked() < 2 {
            assert!(Instant::now() < end, "{late}: {said} {}", logs(&squeal));
            std::thread::sleep(Duration::from_millis(50));
        }
        let (code, _) = cli(&r, &r.root, &["stop"]);
        assert_eq!(code, Some(0), "{said}");
        let (code, said) = cli(&r, &r.root, &run);
        let Some(then) = then else {
            assert_eq!(code, Some(1), "{late}: {said} {}", logs(&squeal));
            continue;
        };
        assert_eq!(code, Some(0), "{late}: {said} {}", logs(&squeal));
        r.put(then, "throw new Error('broken');export const x=1;");
        let (code, said) = cli(&r, &r.root, &run);
        assert_eq!(code, Some(1), "{late}: {said} {}", logs(&squeal));
    }
}

fn install(at: &Path, pick: &str) {
    let _ = fs::remove_dir_all(at.join("node_modules"));
    packages(at);
    fs::write(at.join("node_modules/.pick"), pick).unwrap();
}
/// Installs them. A runner that starts within 50 ms after the last change of a
/// folder marks nothing, and a daemon that is there already starts one at once.
fn packages(at: &Path) {
    pnpm::install(at);
    std::thread::sleep(Duration::from_millis(200));
}
/// Four tests, and the first one fails with `two`.
fn picking(config: &str) -> Repo {
    let r = Repo::new();
    r.only_vitest("globals:false", "");
    r.put("vitest.config.mjs", config);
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
    r
}

/// The test passes with the walk of the first worktree.
fn fails_by_its_own_walk(args: &[&str]) {
    let r = picking(CONFIG);
    install(&r.root, "one");
    let (code, text) = cli(&r, &r.root, &["run", "--all", "--wait", "60000"]);
    assert_eq!(code, Some(0), "{text}");
    let squeal = r.root.join(".git/squeal");
    until(|| logs(&squeal).contains("4 of 4 stored for other worktrees"));
    let at: PathBuf = r.root.with_file_name("b");
    let add = ["worktree", "add", "-q", "--detach", at.to_str().unwrap()];
    assert!(r.cmd("git").args(add).status().unwrap().success());
    install(&at, "two");
    let (code, text) = cli(&r, &at, &[args, &["--wait", "60000"]].concat());
    let logs = logs(&squeal);
    assert_eq!(code, Some(1), "{text} {logs}");
    assert!(logs.contains("4 taken over from other worktrees"), "{logs}");
}
