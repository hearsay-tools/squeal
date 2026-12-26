//! 032-886. A load of a folder found names missing. What comes there during the
//! run, after it, or in another worktree is never hidden behind the pass.
use super::own_folders::LOAD;
use super::scratch::{git, project};
use super::*;

/// The folder that the test loads, a name that Node missed there, and what a
/// file of that name says. The run makes the first two folders and removes them.
const MISSED: [(&str, &str, &str); 3] = [
    ("tmp/gen", "tmp/gen.json", "2"),
    ("tmp/gen/plug", "tmp/gen/plug.json", "2"),
    (
        "lib/box",
        "lib/box/package.json",
        r#"{"main":"other.json"}"#,
    ),
];

fn repo(t: &Scratch, body: &str) {
    project(t, "", &["tmp/keep"], &[], &format!("{LOAD}{body}"));
    fs::create_dir_all(t.0.join("repo/lib/box")).unwrap();
    t.write("lib/box/index.json", "1");
    t.write("lib/box/other.json", "2");
    git(t, &["add", "-A"]);
}

fn loads(folder: &str) -> String {
    let (make, leave) = match folder {
        "lib/box" => (String::new(), String::new()),
        _ => (
            format!(
                "fs.mkdirSync('{folder}',{{recursive:true}});fs.writeFileSync('{folder}/index.json','1');"
            ),
            format!(
                "fs.rmSync('{folder}',{{recursive:true}});try{{fs.rmdirSync('tmp/gen')}}catch{{}}"
            ),
        ),
    };
    format!("{make}const v=load('{folder}');{leave}if(v!==1)throw Error('found');")
}

pub(super) fn put(t: &Scratch, name: &str, text: &str) {
    let at = t.0.join("repo").join(name);
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    fs::write(at, text).unwrap();
}

/// Until a run is accepted and only waits for the store. What the runs taught.
pub(super) fn accepted(e: &mut WorktreeEngine) -> (u64, squeal_json::Value) {
    let (mut taught, mut token) = (None, 0);
    until(|| {
        e.step(0, 1000).unwrap();
        let Some((id, write)) = e.pending() else {
            return false;
        };
        let done = matches!(write, Write::Results(r) if r.files[0].decision == Decision::Accepted);
        taught = e.learned().cloned().or(taught.take());
        token = id;
        if !done {
            e.ack(id).unwrap();
        }
        done
    });
    (token, taught.unwrap())
}

/// The next result is of a run that found the name.
pub(super) fn finds(e: &mut WorktreeEngine, key: &str) {
    while result(e, 0).files[0].decision != Decision::Accepted {}
    let file = &e.status().files[0];
    assert_ne!(file.key, key);
    let states = &file.known.as_ref().unwrap().states;
    assert_eq!(states[0].outcome, Outcome::Fail);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_that_comes_before_the_result_is_saved_runs_the_test_again() {
    for (folder, name, text) in MISSED {
        println!("{name}");
        let t = Scratch::new("missed-saved");
        repo(&t, &loads(folder));
        let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        let (token, _) = accepted(&mut e);
        let key = e.status().files[0].key.clone();
        put(&t, name, text);
        e.ack(token).unwrap();
        e.reconcile();
        finds(&mut e, &key);
        e.shutdown().unwrap();
    }
}

/// Node skips a link that it cannot follow and loads the folder. Its name and
/// those that it asks for next are inputs all the same.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_link_that_cannot_be_followed_hides_no_name() {
    let new = [("lib/box.js", "module.exports=2"), ("lib/box.json", "2")];
    // A link to itself, and one to a file in a folder that is shut.
    for (shut, (name, text)) in [false, true]
        .into_iter()
        .flat_map(|shut| new.map(|n| (shut, n)))
    {
        println!("{shut} {name}");
        let t = Scratch::new("missed-link");
        repo(&t, &loads("lib/box"));
        let folder = t.0.join("shut");
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("x.js"), "module.exports=1").unwrap();
        let mode = |mode| {
            let mode = std::os::unix::fs::PermissionsExt::from_mode(mode);
            fs::set_permissions(&folder, mode).unwrap();
        };
        mode(0);
        let to = match shut {
            true => folder.join("x.js"),
            false => "box.js".into(),
        };
        std::os::unix::fs::symlink(to, t.0.join("repo/lib/box.js")).unwrap();
        t.write("lib/package.json", r#"{"type":"commonjs"}"#);
        git(&t, &["add", "-A"]);
        let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        super::scratch::saves(&mut e);
        let key = e.status().files[0].key.clone();
        let _ = fs::remove_file(t.0.join("repo").join(name));
        put(&t, name, text);
        e.reconcile();
        finds(&mut e, &key);
        e.shutdown().unwrap();
        mode(0o700);
    }
}

/// The daemon stops, and another one starts on the same store: here, or in a
/// worktree beside it. Without the name the pass is handed on by its key.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_pass_is_handed_on_only_where_the_name_is_missing_too() {
    for (folder, name, text) in MISSED {
        let t = Scratch::new("missed-later");
        repo(&t, &loads(folder));
        let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        let (token, taught) = accepted(&mut e);
        e.ack(token).unwrap();
        let key = e.status().files[0].key.clone();
        let mut seed = owed::seed_of(&e, true);
        seed.observed = Some(taught.clone());
        e.shutdown().unwrap();
        let beside = Scratch::new("missed-beside");
        repo(&beside, &loads(folder));
        for (t, seed, there) in [
            (&t, &seed, false),
            (&t, &seed, true),
            (&beside, &Seed::default(), false),
            (&beside, &Seed::default(), true),
        ] {
            let here = t.0 != beside.0;
            println!("{name} here {here} there {there}");
            if there {
                put(t, name, text);
            }
            let mut reg = t.reg();
            reg.incarnation = format!("again-{there}");
            let mut seed = seed.clone();
            seed.observed = Some(taught.clone());
            let mut e = WorktreeEngine::start(reg, seed, 0).unwrap();
            if there {
                finds(&mut e, &key);
            } else if here {
                until(|| {
                    assert!(pump(&mut e, 0).is_none());
                    e.status().ready
                });
                let file = &e.status().files[0];
                assert!(file.current && file.key == key);
            } else {
                // No store here, so it runs, at the key of the other one.
                assert_eq!(result(&mut e, 0).files[0].decision, Decision::Accepted);
                assert_eq!(e.status().files[0].key, key);
            }
            e.shutdown().unwrap();
        }
    }
}

/// A program makes the name after the load, and removes it when the test has
/// read it another way. The word of the load says nothing of that read.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_that_a_second_read_found_leaves_no_result() {
    let sh = |line: &str| format!("execFileSync('/bin/sh',['-c','{line}']);");
    for (folder, name, _) in MISSED {
        let dir = std::path::Path::new(name).parent().unwrap().display();
        for read in [
            format!("fs.existsSync('{name}')"),
            format!("fs.readFileSync('{name}')"),
            format!("fs.readdirSync('{dir}')"),
            format!(
                "execFileSync(process.execPath,['-e','fs.existsSync(process.argv[1])','{name}'])"
            ),
        ] {
            // A listing of a folder that the run made is in no report (032-526).
            if name == "tmp/gen/plug.json" && read.contains("readdir") {
                continue;
            }
            let t = Scratch::new("missed-second");
            let seen = format!(
                "const v=load('{folder}');{}{read};{}",
                sh(&format!("echo 1 >{name}")),
                sh(&format!("rm {name}"))
            );
            let body = loads(folder).replace(&format!("const v=load('{folder}');"), &seen);
            assert!(body.contains(&seen));
            repo(&t, &body);
            let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
            let batch = result(&mut e, 0);
            println!("{name} {read} {:?}", batch.files[0].decision);
            assert_ne!(batch.files[0].decision, Decision::Accepted);
            e.shutdown().unwrap();
        }
    }
}
