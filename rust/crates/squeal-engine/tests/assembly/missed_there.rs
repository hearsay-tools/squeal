//! 032-1073. The names that an import misses, as in `missed_imports.rs`, of a run
//! on a remote machine. Each invariant has the guest's side and this one.
use super::missed_names::put;
use super::owed::seed_of;
use super::scratch::{git, project, spec};
use super::*;

/// Both test files reach the import, so its names count for both.
const LOADER: &str = "export const load=p=>import(/* @vite-ignore */ p).then(m=>m.default,()=>0);";
const LOAD: &str = "const {load}=await import('./lib/load.mjs');";
const FILES: [&str; 2] = ["a.test.mjs", "b.test.mjs"];

fn repo(t: &Scratch, ignore: &str, a: &str) {
    project(t, ignore, &[], &[], &format!("{LOAD}{a}"));
    put(t, "lib/load.mjs", LOADER);
    let b = format!("{LOAD}if(typeof load!=='function')throw Error('v');");
    spec(t, FILES[1], &b);
    git(t, &["add", "-A"]);
}
fn there(t: &Scratch) -> WorktreeEngine {
    remote::loopback(t, "vitest", "remote")
}

/// It makes its module in a new folder, which is below the project for Vite.
fn temporary(folder: &str, name: &str) -> String {
    format!(
        "const tmp='/tmp';const d={folder};fs.writeFileSync(d+'/m.mjs','export default 1');\
try{{if(await load(d+'/{name}')!==1)throw Error('v')}}finally{{fs.rmSync(d,{{recursive:true}})}}"
    )
}
const NEW: &str = "fs.mkdtempSync(tmp+'/squeal-1073-')";

/// Until both files have a result, or `false`. Each at the first go.
fn both(e: &mut WorktreeEngine, machine: Option<&str>) -> Vec<String> {
    let (mut taught, mut seen) = (vec![], vec![]);
    until(|| {
        if let Some(v) = e.learned() {
            for row in v["observed"].as_array().unwrap() {
                let paths = row["paths"].as_array().unwrap().iter();
                taught.extend(paths.filter_map(|p| p.as_str().map(str::to_owned)));
            }
        }
        let batch = pump(e, 0);
        for file in batch.into_iter().flat_map(|b| b.files) {
            assert_eq!(file.decision, Decision::Accepted, "{file:?}");
            assert_eq!(file.remote.as_deref(), machine);
            seen.push(file.file.path);
        }
        seen.len() == 2
    });
    seen.sort();
    assert_eq!(seen, FILES);
    let s = e.status();
    assert!(s.files.iter().all(|f| f.current), "{:?}", s.files);
    taught
}
fn keys(e: &WorktreeEngine) -> Vec<String> {
    let mut files = e.status().files;
    files.sort_by(|a, b| a.file.path.cmp(&b.file.path));
    files.into_iter().map(|f| f.key).collect()
}
fn edit(t: &Scratch, e: &mut WorktreeEngine, n: usize) {
    for name in FILES {
        let text = fs::read_to_string(t.0.join("repo").join(name)).unwrap();
        t.write(name, &format!("{text}//{n}\n"));
    }
    e.reconcile();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_module_in_a_new_temporary_folder_refuses_no_remote_run() {
    for (folder, name) in [
        (NEW, "m.mjs"),
        (
            "(d=>(fs.mkdirSync(d),d))(tmp+'/squeal-1073-'+crypto.randomUUID())",
            "m",
        ),
    ] {
        let t = Scratch::new("missed-there");
        repo(&t, "", &temporary(folder, name));
        let mut e = there(&t);
        for n in 0..3 {
            let taught = both(&mut e, Some("fake"));
            let of_tmp: Vec<_> = taught.iter().filter(|p| p.starts_with("tmp")).collect();
            assert!(of_tmp.iter().all(|p| *p == "tmp"), "{n} {of_tmp:?}");
            edit(&t, &mut e, n);
        }
        e.shutdown().unwrap();
    }
}

/// The key of a pass is the same wherever it ran, and what stands for the
/// missed names ends it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_pass_counts_here_and_there_until_the_topmost_name_comes() {
    for remote_first in [true, false] {
        for comes in ["file", "folder", "link"] {
            println!("remote first {remote_first} {comes}");
            let (t, beside) = (Scratch::new("missed-first"), Scratch::new("missed-next"));
            for t in [&t, &beside] {
                repo(t, "", &temporary(NEW, "m.mjs"));
            }
            let start = |t: &Scratch, remote: bool, seed: Seed| {
                let pools = t.0.join(".config/squeal/pools.json");
                let _ = fs::remove_file(pools);
                match remote {
                    true => remote::loopback_with(t, "vitest", "remote", seed),
                    false => {
                        let mut reg = t.reg();
                        reg.incarnation = "again".into();
                        WorktreeEngine::start(reg, seed, 0).unwrap()
                    }
                }
            };
            let machine = |remote: bool| remote.then_some("fake");
            let mut e = start(&t, remote_first, Seed::default());
            let mut learned = None;
            let mut seen = 0;
            until(|| {
                learned = e.learned().cloned().or(learned.take());
                let batch = pump(&mut e, 0);
                for f in batch.into_iter().flat_map(|b| b.files) {
                    assert_eq!(f.decision, Decision::Accepted, "{f:?}");
                    assert_eq!(f.remote.as_deref(), machine(remote_first));
                    seen += 1;
                }
                seen == 2
            });
            let key = keys(&e);
            let mut seed = seed_of(&e, true);
            seed.observed.clone_from(&learned);
            e.shutdown().unwrap();
            // The other worktree has no result, so it runs, at the same key.
            let mut e = start(&beside, !remote_first, Seed::default());
            both(&mut e, machine(!remote_first));
            assert_eq!(keys(&e), key);
            e.shutdown().unwrap();
            // The other place takes the result as it is.
            let mut e = start(&t, !remote_first, seed);
            if !remote_first {
                e.wake_remote(true).unwrap();
            }
            until(|| {
                assert!(pump(&mut e, 0).is_none());
                e.status().ready
            });
            assert!(e.status().files.iter().all(|f| f.current));
            assert_eq!(keys(&e), key);
            comes_here(&t, "tmp", comes);
            e.reconcile();
            until(|| {
                pump(&mut e, 0);
                let s = e.status();
                s.ready && s.files.iter().all(|f| !key.contains(&f.key))
            });
            e.shutdown().unwrap();
        }
    }
}

/// Something at `name`. A link leads to a folder with the missed module in it.
fn comes_here(t: &Scratch, name: &str, what: &str) {
    let at = t.0.join("repo").join(name);
    match what {
        "file" => put(t, name, "x"),
        "folder" => fs::create_dir_all(at).unwrap(),
        "link" => {
            put(t, "../out/deep/m.mjs", "export default 2;");
            std::os::unix::fs::symlink(t.0.join("out"), at).unwrap()
        }
        _ => put(t, name, "export default 2;"),
    }
}

/// A test waits on the guest until this side has gone on.
fn held(t: &Scratch, before: &str, after: &str) -> String {
    let dir = t.0.display();
    format!(
        "{before}fs.writeFileSync('{dir}/entered','');\
while(fs.existsSync('{dir}/gate'))await new Promise(r=>setTimeout(r,10));{after}"
    )
}
const MISSES: &str = "if(await load('/gen/deep/m.mjs')!==0)throw Error('found');";

/// It comes here once the machine has its files. The run there cannot see it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_that_comes_here_during_a_remote_run_leaves_no_pass() {
    for (name, what) in [
        ("gen/deep/m.mjs", "module"),
        ("gen", "file"),
        ("gen", "folder"),
        ("gen", "link"),
        ("gen/deep", "folder"),
    ] {
        println!("{name} {what}");
        let t = Scratch::new("missed-meanwhile");
        repo(&t, "", &held(&t, MISSES, ""));
        fs::write(t.0.join("gate"), "").unwrap();
        let mut e = there(&t);
        until(|| {
            assert!(pump(&mut e, 0).is_none());
            t.0.join("entered").exists()
        });
        comes_here(&t, name, what);
        fs::remove_file(t.0.join("gate")).unwrap();
        for file in result(&mut e, 0).files {
            assert_ne!(file.decision, Decision::Accepted, "{file:?}");
        }
        if what == "module" {
            fails(&mut e);
        }
        e.shutdown().unwrap();
    }
}

/// Until `a` has a result of its own again: it found the module.
fn fails(e: &mut WorktreeEngine) {
    loop {
        let batch = result(e, 0);
        let mut files = batch.files.iter();
        let a = files.find(|f| f.file.path == FILES[0]);
        if let Some(a) = a.filter(|a| a.decision == Decision::Accepted) {
            assert_eq!(a.states[0].outcome, Outcome::Fail, "{a:?}");
            return;
        }
    }
}

/// Git ignores it, so the machine never gets it and misses the name.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_that_only_this_machine_has_leaves_no_pass() {
    for (name, what) in [("gen/deep/m.mjs", "module"), ("gen", "link")] {
        println!("{name} {what}");
        let t = Scratch::new("missed-only-here");
        repo(&t, "gen\n", MISSES);
        comes_here(&t, name, what);
        let mut e = there(&t);
        for _ in 0..3 {
            let batch = result(&mut e, 0);
            for f in batch.files.iter().filter(|f| f.file.path == FILES[0]) {
                println!("{:?} {:?} {:?}", f.decision, f.remote, f.states);
                // The state of the file as a whole follows those of its tests.
                assert!(f.states.first().is_none_or(|s| s.outcome != Outcome::Pass));
            }
            // It ran here. No result is kept of a load through a link.
            let ran = |d: &_| matches!(d, Decision::Accepted | Decision::Seen);
            if batch.files.iter().any(|f| ran(&f.decision)) {
                break;
            }
        }
        e.shutdown().unwrap();
    }
}

/// Git ignores the module, so the machine never got it, and it goes here while
/// the run lasts. What stood here says nothing of what the run missed.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_that_goes_here_during_a_remote_run_leaves_no_pass() {
    let t = Scratch::new("missed-goes");
    repo(&t, "gen\n", &held(&t, MISSES, ""));
    comes_here(&t, "gen/deep/m.mjs", "module");
    fs::write(t.0.join("gate"), "").unwrap();
    let mut e = there(&t);
    until(|| {
        assert!(pump(&mut e, 0).is_none());
        t.0.join("entered").exists()
    });
    fs::remove_dir_all(t.0.join("repo/gen")).unwrap();
    fs::remove_file(t.0.join("gate")).unwrap();
    for file in result(&mut e, 0).files {
        assert_ne!(file.decision, Decision::Accepted, "{file:?}");
    }
    e.shutdown().unwrap();
}

/// The folder was here before the run, with nothing in it that an import asks
/// for. So each place misses the same names.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_stood_here_refuses_no_remote_run() {
    for (ignore, holds) in [
        ("", ""),
        ("tmp\n", ""),
        ("tmp\n", "tmp/other"),
        ("", "tmp/other"),
    ] {
        println!("{ignore:?} {holds}");
        let t = Scratch::new("missed-stood");
        repo(&t, ignore, &temporary(NEW, "m.mjs"));
        fs::create_dir(t.0.join("repo/tmp")).unwrap();
        if !holds.is_empty() {
            put(&t, holds, "1");
        }
        // The names beside it are to be older than the launch.
        std::thread::sleep(Duration::from_millis(100));
        let mut e = there(&t);
        both(&mut e, Some("fake"));
        e.shutdown().unwrap();
    }
}

/// The name comes on the machine after the import has missed it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_that_the_machine_had_during_the_run_leaves_no_pass() {
    let make = "execFileSync('/bin/sh',['-c','mkdir -p gen/deep;echo \"export default 2;\" >gen/deep/m.mjs']);";
    let gone = "fs.rmSync('gen',{recursive:true});";
    for (then, look) in [
        // It is still there when the machine proves its files.
        ("left", String::new()),
        // It is gone again, but something else has seen it.
        (
            "import",
            format!("if(await load('/gen/deep/m.mjs?2')!==2)throw Error('v');{gone}"),
        ),
        (
            "exists",
            format!("if(!fs.existsSync('gen/deep/m.mjs'))throw Error('v');{gone}"),
        ),
        ("reads", format!("fs.readFileSync('gen/deep/m.mjs');{gone}")),
        // No import has asked for this one.
        (
            "other",
            format!(
                "fs.writeFileSync('gen/x','1');execFileSync('/bin/rm',['gen/x']);if(fs.existsSync('gen/x'))throw Error('v');{gone}"
            ),
        ),
    ] {
        let t = Scratch::new("missed-guest");
        repo(&t, "", &format!("{MISSES}{make}{look}"));
        let mut e = there(&t);
        let batch = result(&mut e, 0);
        let a = batch
            .files
            .iter()
            .find(|f| f.file.path == FILES[0])
            .unwrap();
        println!("{then} {:?} {:?}", a.decision, a.states);
        assert_ne!(a.decision, Decision::Accepted, "{then}");
        assert!(!t.0.join("repo/gen").exists());
        e.shutdown().unwrap();
    }
}

/// A missed name of the project itself, which no run makes.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_that_comes_after_a_remote_run_runs_the_test_again() {
    for (import, name) in [
        ("/gen/deep/m.mjs", "gen/deep/m.mjs"),
        ("./none", "lib/none.mjs"),
    ] {
        println!("{name}");
        let t = Scratch::new("missed-after");
        repo(
            &t,
            "",
            &format!("if(await load('{import}')!==0)throw Error('found');"),
        );
        let mut e = there(&t);
        both(&mut e, Some("fake"));
        let key = keys(&e);
        put(&t, name, "export default 2;");
        e.reconcile();
        fails(&mut e);
        assert_ne!(keys(&e)[0], key[0]);
        e.shutdown().unwrap();
    }
}

/// Another test asked for the name before, so the ledger knows that it is
/// missing. The key grows by a file too. As before, that costs no second run.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_known_to_be_missing_costs_a_remote_run_nothing() {
    let t = Scratch::new("missed-known");
    repo(&t, "", "fs.existsSync('none.txt');");
    put(&t, "data.txt", "1");
    let mut e = there(&t);
    until(|| {
        pump(&mut e, 0);
        let s = e.status();
        s.ready && !s.running && s.files.iter().all(|f| f.current)
    });
    let more = "fs.existsSync('none.txt');fs.readFileSync('data.txt');";
    spec(&t, FILES[1], &format!("{LOAD}{more}load;"));
    e.reconcile();
    let file = &result(&mut e, 0).files[0];
    assert_eq!(file.decision, Decision::Accepted, "{file:?}");
    e.shutdown().unwrap();
}

/// Pilot for 032-1073: a tracked ancestor can change while a remote run misses
/// a child. The pass must not survive the create/remove window.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn pilot_tracked_ancestor_changes_during_remote_run_refuse_pass() {
    for round in 0..2 {
        let t = Scratch::new(&format!("missed-tracked-ancestor-{round}"));
        repo(&t, "", &held(&t, "if(await load('/src/x.mjs')!==0)throw Error('found');", ""));
        put(&t, "src/keep.mjs", "export default 1;");
        git(&t, &["add", "-A"]);
        let mut e = there(&t);
        until(|| {
            assert!(pump(&mut e, 0).is_none());
            t.0.join("entered").exists()
        });
        put(&t, "src/x.mjs", "export default 2;");
        fs::remove_file(t.0.join("repo/src/x.mjs")).unwrap();
        fs::remove_file(t.0.join("entered")).unwrap();
        fs::remove_file(t.0.join("gate")).unwrap();
        let batch = result(&mut e, 0);
        let file = batch
            .files
            .iter()
            .find(|f| f.file.path == FILES[0])
            .unwrap();
        assert_ne!(file.decision, Decision::Accepted, "round {round}: {file:?}");
        e.shutdown().unwrap();
    }
}
