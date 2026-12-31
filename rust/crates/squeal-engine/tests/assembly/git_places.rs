//! 032-1263. The key of a test that reads the settings of the repository has them
//! from the side where it runs: from here, from the machine as it says them, or from
//! both. A pass there is no answer for a run here, nor the other way round.
use super::git_look::{ONE, commit, plain_settings, switch};
use super::owed::seed_of;
use super::scratch::{git, project, spec};
use super::*;
use squeal_json::{Value, array, object};

/// It asks as a test does that finds its settings, and says which ones it found.
const READ: &str = "fs.statSync('.git');let c='';\
try{c=fs.readFileSync('.git/config','utf8')}catch{}if(c.includes('red'))throw Error('red');";

fn machine(t: &Scratch, seed: Seed, more: &[(&str, Value)]) -> WorktreeEngine {
    let mut lane = object! {
        "target"=>"fake", "runners"=>array!["vitest"], "lanes"=>"all", "planning"=>"remote",
        "environmentMode"=>"remote-key", "whenLost"=>"not-run", "diskCheck"=>object!{"enabled"=>false}
    };
    if let Value::Object(lane) = &mut lane {
        for (name, value) in more {
            lane.insert(*name, value.clone());
        }
    }
    let repo = t.0.join("repo");
    let settings = object! {"repositories"=>object!{repo.to_str().unwrap()=>lane}};
    remote::loopback_pool(t, seed, settings)
}
/// Both sides have the plain settings of `git init`.
fn repository(name: &str, ignored: &[&str], body: &str) -> Scratch {
    let t = Scratch::new(name);
    let ignore = if ignored.is_empty() { "" } else { "data/\n" };
    project(&t, ignore, &[], ignored, body);
    switch(&t, "one");
    fs::write(t.0.join("guest-head"), ONE).unwrap();
    plain_settings(&t);
    t
}
/// The tests with a new result until all have one, each with the machine of the last.
fn run(e: &mut WorktreeEngine, awaited: &str) -> Vec<(String, bool, Outcome)> {
    let mut ran: Vec<(String, bool, Outcome)> = vec![];
    until_in(30, || {
        for file in pump(e, 0).into_iter().flat_map(|batch| batch.files) {
            println!(
                "  {}: {:?} on {:?}",
                file.file.path, file.decision, file.remote
            );
            if file.decision == Decision::Accepted {
                let outcome = match file.states.iter().any(|s| s.outcome == Outcome::Fail) {
                    true => Outcome::Fail,
                    false => Outcome::Pass,
                };
                ran.retain(|(path, ..)| *path != file.file.path);
                ran.push((file.file.path.clone(), file.remote.is_some(), outcome));
            }
        }
        let s = e.status();
        let all = s.ready && !s.running && s.files.iter().all(|file| file.current);
        all && ran.iter().any(|(path, ..)| path == awaited)
    });
    ran.sort_by(|a, b| a.0.cmp(&b.0));
    ran
}
fn rests(e: &mut WorktreeEngine) {
    for _ in 0..100 {
        assert!(pump(e, 0).is_none());
        std::thread::sleep(Duration::from_millis(4));
    }
}

/// Planning is on the machine for the whole project, and one test runs here. `b`
/// runs there, and looks at nothing in `.git`.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_test_that_runs_here_has_our_settings() {
    let data = format!("fs.readFileSync('data/x');{READ}");
    let own = |name| object! {name=>array!["a.test.mjs"]};
    let edits = [("lanes", array!["edit"])];
    for (what, body, remote, lane) in [
        ("alwaysLocal", READ, own("alwaysLocal"), &[][..]),
        ("needsRepository", READ, own("needsRepository"), &[]),
        ("an ignored input", &data, object! {}, &[]),
        ("lanes", READ, object! {}, &edits),
    ] {
        println!("{what}");
        let ignored: &[&str] = if body == READ { &[] } else { &["data/x"] };
        let t = repository("git-placed", ignored, body);
        let policy = object! {
            "baseline"=>object!{"onStart"=>"lookup-then-run-missing"}, "coverage"=>object!{"enabled"=>false}, "remote"=>remote
        };
        t.write("squeal.config.json", &squeal_json::to_string(&policy));
        spec(&t, "b.test.mjs", "");
        git(&t, &["add", "-A"]);
        commit(&t, "one");
        let mut e = machine(&t, Seed::default(), lane);
        let there = what != "lanes";
        let first = run(&mut e, "a.test.mjs");
        assert_eq!(first[0], ("a.test.mjs".into(), false, Outcome::Pass));
        assert_eq!(first[1], ("b.test.mjs".into(), there, Outcome::Pass));
        git(&t, &["config", "user.x", "red"]);
        e.reconcile();
        // It is the only one that runs again, and it finds what stands here.
        let again = run(&mut e, "a.test.mjs");
        assert_eq!(again, [("a.test.mjs".into(), false, Outcome::Fail)]);
        rests(&mut e);
        e.shutdown().unwrap();
    }
}

/// The setup of the project or `git` itself writes there: `core.hooksPath` of husky, a
/// template. So the machine says what it has, at each connection.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_pass_from_a_machine_is_one_of_the_settings_that_stand_there() {
    let t = repository("git-setup", &[], READ);
    let plain = fs::read_to_string(t.0.join("guest-config")).unwrap();
    let there = |more: &str| fs::write(t.0.join("guest-config"), plain.clone() + more).unwrap();
    let eager = [("start", Value::from("eager"))];
    there("\thooksPath = .husky\n");
    let mut e = machine(&t, Seed::default(), &eager);
    let pass = ("a.test.mjs".into(), true, Outcome::Pass);
    assert_eq!(run(&mut e, "a.test.mjs"), [pass]);
    // Ours are not there.
    git(&t, &["config", "user.x", "red"]);
    e.reconcile();
    rests(&mut e);
    assert!(e.status().files[0].current);
    let was = e.status().files[0].key.clone();
    let learned = e.learned().cloned();
    let again = |e: WorktreeEngine| {
        let mut seed = seed_of(&e, true);
        seed.observed = learned.clone();
        e.shutdown().unwrap();
        machine(&t, seed, &eager)
    };
    // Another connection to the same.
    let mut e = again(e);
    until(|| {
        assert!(pump(&mut e, 0).is_none());
        e.status().ready && e.status().files[0].current
    });
    assert_eq!(e.status().files[0].key, was);
    there("\thooksPath = .husky\n[user]\n\tx = red\n");
    let mut e = again(e);
    let fail = ("a.test.mjs".into(), true, Outcome::Fail);
    assert_eq!(run(&mut e, "a.test.mjs"), [fail]);
    assert_ne!(e.status().files[0].key, was);
    e.shutdown().unwrap();
}

/// The machine is lost, and its runs take place here (`whenLost`). A session hears
/// what they say, and none is a result: the machine has the last word.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_run_that_a_lost_machine_leaves_to_us_is_told_and_not_saved() {
    for (ours, linked, by_edit) in [
        (true, false, true),
        (true, false, false),
        (false, false, true),
        (true, true, false),
    ] {
        println!("ours {ours} linked {linked} by an edit {by_edit}");
        // The host that started the worker of this test.
        let t = Scratch::new("git-lost");
        let host = t.0.join("host");
        let host_of = format!(
            "fs.writeFileSync('{}',String(process.ppid));{READ}",
            host.display()
        );
        project(&t, "", &[], &[], &host_of);
        switch(&t, "one");
        fs::write(t.0.join("guest-head"), ONE).unwrap();
        plain_settings(&t);
        if ours {
            git(&t, &["config", "user.x", "red"]);
        }
        if linked {
            super::git_entry::link(&t);
        }
        let mut e = machine(&t, Seed::default(), &[("whenLost", "local".into())]);
        let pass = ("a.test.mjs".into(), true, Outcome::Pass);
        assert_eq!(run(&mut e, "a.test.mjs"), [pass]);
        fs::write(t.0.join("lost"), "").unwrap();
        let pid = fs::read_to_string(&host).unwrap();
        let killed = Command::new("/bin/kill").args(["-9", &pid]).status();
        assert!(killed.unwrap().success());
        spec(&t, "a.test.mjs", &format!("{host_of}//edit\n"));
        e.reconcile();
        let file = result(&mut e, 0).files.remove(0);
        assert!(file.there_only);
        assert_eq!((file.decision, file.remote), (Decision::Seen, None));
        let fails = file.states.iter().any(|s| s.outcome == Outcome::Fail);
        assert_eq!(fails, ours && !linked);
        rests(&mut e);
        let file = &e.status().files[0];
        assert!(!file.current);
        assert!(file.known.as_ref().unwrap().key.is_none());
        fs::remove_file(t.0.join("lost")).unwrap();
        // Nothing asks the machine again on its own, as that would keep it awake
        // (`idleSleepMinutes`), also once the pause of 30 s is over.
        let starts = || fs::read_to_string(t.0.join("starts")).unwrap().len();
        let before = starts();
        if by_edit {
            fs::write(t.0.join("ahead"), "31000").unwrap();
        }
        rests(&mut e);
        assert_eq!(starts(), before);
        assert!(!e.status().files[0].current);
        if by_edit {
            spec(&t, "a.test.mjs", &format!("{host_of}//more\n"));
            e.reconcile();
        } else {
            // As a named `status --wait` or `run` asks. It waits for no pause.
            let file = e.status().files[0].file.clone();
            e.request(&[file], 60_000).unwrap();
        }
        // The first one can still be of a run here, beside the new connection.
        let mut last = None;
        until_in(30, || {
            last = pump(&mut e, 0).or(last.take());
            e.status().files[0].current
        });
        let file = last.unwrap().files.remove(0);
        assert_eq!(file.decision, Decision::Accepted);
        assert_eq!(file.remote.as_deref(), Some("fake"));
        e.shutdown().unwrap();
    }
}
