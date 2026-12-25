//! 032-613: the tests themselves, or a program beside them, write into a folder
//! that a package links to.
use super::linked_folders::{npm, package, with_vitest, write};
use super::linked_modules::node_test;
use super::linked_saves::{Between, During, RIGHT, Session, TEST};
use super::*;
use Outcome::{Fail, Pass, Unknown};
use std::{os::unix::fs::symlink, process::Command};

/// It writes something new into its folder each time it is loaded. `file` can
/// be a template. A `broken` file there breaks the package.
fn writes(file: &str) -> String {
    format!(
        "import fs from 'node:fs';const at=n=>new URL(n,import.meta.url);const file=at(`./{file}`);\
         fs.mkdirSync(at('./dist'),{{recursive:true}});\
         const broken=fs.existsSync(file)&&String(fs.readFileSync(file)).startsWith('broken');\
         if(!broken)fs.writeFileSync(file,'//'+process.hrtime.bigint());export default broken?2:1;"
    )
}

/// The first result comes after a few runs, and then one run for each edit.
fn own_file(t: &Scratch) {
    let mut s = Session::new(t, &writes("dist/built.js"), 5.0);
    s.quiet(20.0);
    assert_eq!((s.runs.len(), s.says()), (3, Some(Unknown)));
    let why = s.why();
    assert!(
        why.contains("/dep/dist/built.js); next run not before"),
        "{why}"
    );
    let took = 20.0 + s.until(Pass, 200.0);
    println!("first result after {took} s and {} runs", s.runs.len());
    assert_eq!((s.runs.len(), s.refused, s.refused_other), (6, 5, 0));
    s.tick = 10.0;
    assert_eq!(s.quiet(3_600.0), 0, "runs in a quiet hour");
    s.tick = 1.0;
    // An edit here, and one of another file there, also during a run.
    let name = s.a().unwrap().file.path.clone();
    let text = fs::read_to_string(t.0.join("repo").join(&name)).unwrap();
    t.write(&name, &(text + "//"));
    assert_eq!(s.quiet(60.0), 1);
    s.save("index.js", "export default 2;");
    s.until(Fail, 40.0);
    s.save("index.js", &writes("dist/built.js"));
    s.until(Pass, 40.0);
    assert_eq!((s.runs.len(), s.refused), (9, 5));
    // The result is not for a folder without that file.
    let key = s.key();
    fs::remove_file(t.0.join("dep/dist/built.js")).unwrap();
    s.quiet(31.0);
    assert_ne!(s.key(), key);
    s.e.shutdown().unwrap();
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn node_tests_have_a_result_with_a_package_that_writes_into_its_folder() {
    own_file(&node_test("writes-node"));
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn vitest_has_a_result_with_a_package_that_writes_into_its_folder() {
    own_file(&with_vitest("writes-vitest"));
}

/// Somebody saves the file that is known as the runs' own.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_file_of_the_runs_is_followed_again_when_somebody_saves_it() {
    let t = node_test("writes-saved");
    let mut s = Session::new(&t, &writes("dist/built.js"), 5.0);
    s.until(Pass, 200.0);
    s.quiet(60.0);
    s.save("dist/built.js", "broken");
    s.until(Fail, 40.0);
    // Now nothing writes there, so each save is seen like any other.
    s.save("dist/built.js", "broken still");
    assert_eq!(s.quiet(40.0), 1);
    s.save("dist/built.js", "right");
    s.until(Pass, 300.0);
    s.e.shutdown().unwrap();
}

/// A person saves one file while the package writes another in each run.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn saves_are_seen_beside_a_file_that_the_runs_write() {
    let t = node_test("writes-mix");
    let index = writes("dist/built.js");
    let mut s = Session::new(&t, &index, 5.0);
    let end = 300.0;
    while s.now < end {
        s.second(&mut |s, _| {
            if s.now - s.saved >= 17.0 && s.now < end {
                let text = format!("{index}//{}", s.now);
                s.save("index.js", &text);
            }
        });
    }
    s.save("index.js", "export default 2;");
    let took = s.until(Fail, 330.0);
    println!("mix: right after {took} s, {} runs", s.runs.len());
    s.save("index.js", &index);
    s.until(Pass, 400.0);
    // In the middle of a run, when the other file is known.
    t.write("a.test.mjs", &format!("{TEST}//"));
    let runs = s.runs.len();
    while s.runs.len() == runs {
        s.second(&mut |s, at| {
            if matches!(at, During(_, 2.5)) {
                s.save("index.js", "export default 2;");
            }
        });
    }
    assert_ne!(s.says(), Some(Pass));
    s.until(Fail, 40.0);
    assert_eq!(s.refused_other, 0);
    s.e.shutdown().unwrap();
}

/// No rule finds these: a new name in each run.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn new_names_in_each_run_cost_a_few_runs_an_hour() {
    let t = node_test("writes-names");
    let mut s = Session::new(&t, &writes("dist/${process.pid}.js"), 5.0);
    s.tick = 10.0;
    s.quiet(1_200.0);
    let runs = s.quiet(3_600.0);
    assert!((5..=6).contains(&runs), "{runs}");
    assert_eq!((s.says(), s.refused_other), (Some(Unknown), 0));
    assert!(s.why().contains("/dep/dist/"), "{}", s.why());
    s.e.shutdown().unwrap();
}

/// A program beside writes there all the time.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_folder_that_never_rests_has_no_result_until_it_does() {
    let t = node_test("writes-beside");
    let mut s = Session::new(&t, RIGHT, 5.0);
    let noise = |s: &mut Session, seconds: f64| {
        let end = s.now + seconds;
        while s.now < end {
            s.second(&mut |s, _| {
                let text = s.now.to_string();
                s.save("state.json", &text);
            });
        }
    };
    noise(&mut s, 60.0);
    let runs = s.runs.len();
    noise(&mut s, 600.0);
    assert_eq!((s.runs.len() - runs, s.says()), (0, Some(Unknown)));
    assert!(s.why().contains("/dep/state.json"), "{}", s.why());
    assert_eq!(s.refused_other, 0);
    s.until(Pass, 70.0);
    s.e.shutdown().unwrap();
}

/// A log is known by its name, whoever writes it.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_log_there_is_in_no_key() {
    let t = node_test("writes-log");
    let mut s = Session::new(&t, &writes("dist/run-${process.pid}.log"), 5.0);
    s.until(Pass, 5.0);
    for n in 0..100 {
        s.second(&mut |s, at| {
            if matches!(at, Between(..) | During(..)) {
                s.save("server.log", &n.to_string());
            }
        });
    }
    assert_eq!((s.runs.len(), s.refused), (1, 0));
    // Only a file: this is a folder with such a name.
    s.save("x.log/index.js", "");
    assert_eq!(s.quiet(40.0), 1);
    s.e.shutdown().unwrap();
}

/// Another worktree of the same daemon knows what the first one learned, and
/// its runs do not look like somebody else's.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn worktrees_of_one_daemon_share_what_the_runs_write() {
    let t = node_test("writes-two");
    let mut s = Session::new(&t, &writes("dist/built.js"), 5.0);
    s.until(Pass, 200.0);
    let other = node_test("writes-second");
    symlink(t.0.join("dep"), other.0.join("dep")).unwrap();
    npm(&other.0.join("repo"), "dep");
    other.write("a.test.mjs", TEST);
    let mut o = Session::start(&other, other.reg(), Seed::default(), s.now, 5.0);
    o.until(Pass, 10.0);
    assert_eq!((o.runs.len(), o.refused), (1, 0));
    s.now = o.now;
    assert_eq!(s.quiet(60.0), 0);
    assert_eq!(s.says(), Some(Pass));
    s.e.shutdown().unwrap();
    o.e.shutdown().unwrap();
}

/// Also the home folder, which the child gets as its environment.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_link_to_a_folder_around_the_worktree_or_to_the_home_folder_is_not_read() {
    let name =
        "linked_writes::a_link_to_a_folder_around_the_worktree_or_to_the_home_folder_is_not_read";
    let t = node_test("writes-around");
    let Some(home) = std::env::var_os("SQUEAL_TEST_LINKED_HOME") else {
        let mut child = Command::new(std::env::current_exe().unwrap());
        child.args([name, "--exact", "--include-ignored"]);
        child
            .env("HOME", t.0.join("home"))
            .env("SQUEAL_TEST_LINKED_HOME", t.0.join("home"));
        assert!(child.status().unwrap().success());
        return;
    };
    let home = PathBuf::from(home);
    let mut s = Session::new(&t, RIGHT, 1.0);
    let modules = t.0.join("repo/node_modules");
    symlink("../..", modules.join("around")).unwrap();
    symlink(&home, modules.join("home")).unwrap();
    write(&home.join("file"), "");
    let link = r#"{"packages":{"node_modules/around":{"resolved":"..","link":true},"node_modules/home":{"resolved":"../home","link":true},"node_modules/dep":{"version":"1.0.0"}}}"#;
    fs::remove_file(modules.join("dep")).unwrap();
    package(&modules.join("dep"), "dep", RIGHT);
    write(&modules.join(".package-lock.json"), link);
    s.quiet(31.0);
    s.until(Pass, 40.0);
    let runs = s.runs.len();
    write(&home.join("file"), "1");
    assert_eq!(
        (s.quiet(100.0), s.refused, s.refused_other),
        (0, 0, 0),
        "{runs}"
    );
    let note = s.e.unread_links().unwrap();
    for name in ["around", "home"] {
        let why = format!("because node_modules/{name} is a link to a folder");
        assert!(note.contains(&why), "{note}");
    }
    s.e.shutdown().unwrap();
}
