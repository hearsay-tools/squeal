//! What a queued file waits behind: a native daemon stores a run when it has ended, so
//! status named nothing while one went on (032-1412).
use super::{Repo, remote::Away};
use squeal_json::{Value, object};
use std::{
    fs,
    time::{Duration, Instant},
};

const LAST: &str =
    "`squeal status --wait 60000 <test file>` moves a named one ahead when that tier ends";

/// Three tests of `runner`. `a` and `b` take as long as the file `hold` is there.
fn made(r: &Repo, runner: &str) {
    let node = runner == "node-test";
    let config = object! {"coverage"=>object!{"enabled"=>false},
    "baseline"=>object!{"onStart"=>"lookup-then-run-missing"}};
    let mut config = squeal_json::to_string(&config);
    if node {
        config = config.replacen(
            '{',
            r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"#,
            1,
        );
    } else {
        let vitest = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest");
        std::os::unix::fs::symlink(vitest, r.root.join("node_modules/vitest")).unwrap();
        let of = "export default {test:{cache:false,include:['*.test.mjs'],testTimeout:60000}};";
        fs::write(r.root.join("vitest.config.mjs"), of).unwrap();
    }
    fs::write(r.root.join("squeal.config.json"), config).unwrap();
    fs::remove_file(r.root.join("x.test.mjs")).unwrap();
    for name in ["a", "b", "own"] {
        edit(r, runner, name, "");
    }
}

/// The same after `start`, and all passed.
fn rested(r: &Repo, runner: &str) {
    made(r, runner);
    r.run(&["start"], 0);
    let named = ["--wait=60000", "a.test.mjs", "b.test.mjs", "own.test.mjs"];
    r.status(&named, 0);
}

fn edit(r: &Repo, runner: &str, name: &str, what: &str) {
    let of = if runner == "node-test" {
        "import it from 'node:test'"
    } else {
        "import {it} from 'vitest'"
    };
    let hold = r.home.join("hold");
    let body = if name == "own" {
        String::new()
    } else {
        format!(
            "while(fs.existsSync('{}'))await new Promise(r=>setTimeout(r,20));",
            hold.display()
        )
    };
    let text = format!("{of};import fs from 'node:fs';it('{name}',async()=>{{{body}}});//{what}\n");
    fs::write(r.root.join(format!("{name}.test.mjs")), text).unwrap();
}

fn until(r: &Repo, holds: impl Fn(&Value) -> bool) -> Value {
    let end = Instant::now() + Duration::from_secs(30);
    loop {
        let v = r.status(&[], 0);
        if holds(&v) {
            return v;
        }
        assert!(Instant::now() < end, "{v}");
        std::thread::sleep(Duration::from_millis(50));
    }
}
fn phases(v: &Value, running: i64, queued: i64) -> bool {
    let by = &v["testFilesByPhase"];
    by["running"] == Value::Int(running) && by["queued"] == Value::Int(queued)
}

fn says(r: &Repo, lane: &str, project: &str) {
    let hold = r.home.join("hold");
    for slow in [&["a"][..], &["a", "b"]] {
        fs::write(&hold, "").unwrap();
        for name in slow {
            edit(r, lane, name, &format!("{}", slow.len()));
        }
        let n = slow.len() as i64;
        until(r, |v| phases(v, n, 0));
        edit(r, lane, "own", &format!("{n}"));
        until(r, |v| phases(v, n, 1));
        let behind = match n {
            1 => "a.test.mjs, which runs",
            _ => "a.test.mjs and 1 other test file, which run",
        };
        let behind = format!("queued behind {behind} now in the {lane} lane");
        let text = r.run(&["status"], 0);
        let line = format!("  1 test file {behind}: {project}own.test.mjs; {LAST}\n");
        assert!(text.contains(&line), "{line}{text}");
        assert!(!text.contains("nothing recorded"), "{text}");
        fs::remove_file(&hold).unwrap();
        r.run(&["status", "--wait", "30000", "own.test.mjs"], 0);
        until(r, |v| phases(v, 0, 0));
    }
}

#[test]
#[ignore = "requires pnpm install"]
fn a_queued_node_test_names_the_test_that_runs_now() {
    let r = Repo::new();
    rested(&r, "node-test");
    says(&r, "node-test", "app: ");
}

#[test]
#[ignore = "requires pnpm install"]
fn a_queued_vitest_file_names_the_test_that_runs_now() {
    let r = Repo::new();
    rested(&r, "vitest");
    says(&r, "vitest", "");
}

/// The same where the tests run on another machine, one run at a time there too.
#[test]
#[ignore = "requires pnpm install"]
fn a_file_queued_for_a_machine_names_the_test_that_runs_there() {
    let r = Away::new("not-run", "local");
    let hold = r.0.home.join("hold");
    let there = r.0.home.join("there-now");
    let slow = |what: &str| {
        let text = format!(
            "import {{it}} from 'vitest';import fs from 'node:fs';it('slow',async()=>{{\
             if(process.cwd()!=='{}')fs.writeFileSync('{}','');\
             while(fs.existsSync('{}'))await new Promise(r=>setTimeout(r,20))}},60000);//{what}\n",
            r.0.root.display(),
            there.display(),
            hold.display()
        );
        fs::write(r.0.root.join("slow.test.mjs"), text).unwrap();
    };
    slow("");
    edit(&r.0, "vitest", "own", "");
    r.0.run(&["start"], 0);
    r.0.status(&["--wait=60000", "slow.test.mjs", "own.test.mjs"], 0);
    fs::remove_file(&there).unwrap();
    fs::write(&hold, "").unwrap();
    slow("1");
    until(&r.0, |v| phases(v, 1, 0) && there.exists());
    edit(&r.0, "vitest", "own", "1");
    until(&r.0, |v| phases(v, 1, 1));
    let text = r.0.run(&["status"], 0);
    fs::remove_file(&hold).unwrap();
    let line = format!(
        "  1 test file queued behind slow.test.mjs, which runs now in the vitest lane: own.test.mjs; {LAST}\n"
    );
    assert!(text.contains(&line), "{line}{text}");
    r.0.status(&["--wait=30000", "own.test.mjs"], 0);
}

/// The path comes from the project, so nothing in it stands for a word of ours.
#[test]
fn a_path_that_looks_like_a_template_is_printed_as_it_is() {
    let r = Repo::new();
    rested(&r, "node-test");
    let slow = "api/{command}/$&{squeal}{it}/get";
    fs::create_dir_all(r.root.join(slow).parent().unwrap()).unwrap();
    fs::write(r.home.join("hold"), "").unwrap();
    edit(&r, "node-test", slow, "");
    until(&r, |v| phases(v, 1, 0));
    edit(&r, "node-test", "own", "1");
    until(&r, |v| phases(v, 1, 1));
    let text = r.run(&["status"], 0);
    fs::remove_file(r.home.join("hold")).unwrap();
    let line = format!("queued behind {slow}.test.mjs, which runs now in the node-test lane: ");
    assert!(text.contains(&line), "{line}{text}");
}

/// 032-1414. Vitest's catch-up waits for two minutes without an edit. Status says until
/// when, and what ends that; but a file that waits for a running test still names it.
#[test]
#[ignore = "requires pnpm install"]
fn a_catch_up_that_waits_for_quiet_says_until_when() {
    let r = Repo::new();
    fs::write(r.root.join("dep.mjs"), "export const x = 1;\n").unwrap();
    fs::write(r.root.join("lib.mjs"), "export {x} from './dep.mjs';\n").unwrap();
    for i in 0..9 {
        let text = "import {it} from 'vitest';import {x} from './lib.mjs';it('t',()=>{x});\n";
        fs::write(r.root.join(format!("t{i}.test.mjs")), text).unwrap();
    }
    made(&r, "vitest");
    r.run(&["start"], 0);
    r.run(&["run", "--all", "--wait", "60000"], 0);
    fs::write(r.root.join("dep.mjs"), "export const x = 2;\n").unwrap();
    let quiet = |v: &Value| {
        let groups = v["outstanding"].as_array();
        groups?
            .iter()
            .find_map(|g| g["standing"]["quietUntil"].as_i64())
    };
    let waits = until(&r, |v| phases(v, 0, 5) && quiet(v).is_some());
    let text = r.run(&["status"], 0);
    let line = "  5 test files queued: the vitest lane waits for quiet until ";
    assert!(text.contains(line), "{text}");
    let why = ", 120 s after the last edit that queued catch-up of it: ";
    assert!(text.contains(why), "{text}");
    assert!(
        text.contains("; `squeal run --all` ends the wait\n"),
        "{text}"
    );
    let now = std::time::UNIX_EPOCH.elapsed().unwrap().as_millis() as i64;
    let left = quiet(&waits).unwrap() - now;
    assert!((60_000..=120_000).contains(&left), "{left}");

    let hold = r.home.join("hold");
    fs::write(&hold, "").unwrap();
    edit(&r, "vitest", "a", "1");
    // Some of the catch-up can run beside it.
    let of = |v: &Value, phase: &str, name: &str| {
        let files = v["pendingTestFiles"][phase]["files"].as_array();
        files.is_some_and(|f| f.iter().any(|f| f["path"].as_str() == Some(name)))
    };
    until(&r, |v| of(v, "running", "a.test.mjs"));
    edit(&r, "vitest", "own", "1");
    until(&r, |v| of(v, "queued", "own.test.mjs"));
    let text = r.run(&["status"], 0);
    fs::remove_file(&hold).unwrap();
    assert!(text.contains(" queued behind a.test.mjs"), "{text}");
    assert!(!text.contains("waits for quiet"), "{text}");

    r.run(&["run", "--all", "--wait", "30000"], 0);
    let text = r.run(&["status"], 0);
    assert!(!text.contains("waits for quiet"), "{text}");
}
