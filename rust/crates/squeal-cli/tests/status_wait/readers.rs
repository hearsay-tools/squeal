//! A source path's readers past the edit tier wait in the clone's memory,
//! not as a stored pending phase. A named wait must hold and move them up.
use super::{
    Repo,
    boundary::spawn_via,
    pace::finish,
    relay::{REFRESH, Relay, STATUS},
};
use squeal_json::Value;
use std::{fs, time::Duration};

mod env_files;
mod projects;
mod refused;

// The edit cut needs a runner that answers `affected`: Vitest, as in the
// engine's `discovery/edit.rs`. node:test reaches every reader uncut.
fn readers(r: &Repo, direct: usize, through: usize) {
    readers_with(r, direct, through, r#"{"coverage":{"enabled":false}}"#);
}

pub(super) fn readers_with(r: &Repo, direct: usize, through: usize, config: &str) {
    fs::remove_file(r.root.join("x.test.mjs")).unwrap();
    fs::write(r.root.join(".gitignore"), "node_modules/\n").unwrap();
    std::os::unix::fs::symlink(
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest"),
        r.root.join("node_modules/vitest"),
    )
    .unwrap();
    fs::write(r.root.join("package.json"), r#"{"type":"module"}"#).unwrap();
    fs::write(r.root.join("squeal.config.json"), config).unwrap();
    fs::write(
        r.root.join("vitest.config.mjs"),
        "export default {test:{cache:false,isolate:false,include:['*.test.mjs']}};",
    )
    .unwrap();
    fs::write(r.root.join("lib.mjs"), "export const x = 1;\n").unwrap();
    fs::write(r.root.join("mid.mjs"), "export {x} from './lib.mjs';\n").unwrap();
    let body = |from: &str| {
        format!(
            "import {{it}} from 'vitest';import {{x}} from './{from}';it('x',()=>{{if(x!==1)throw Error('x')}});\n"
        )
    };
    fs::write(r.root.join("lib.test.mjs"), body("lib.mjs")).unwrap();
    for i in 0..direct {
        fs::write(r.root.join(format!("d{i}.test.mjs")), body("lib.mjs")).unwrap();
    }
    for i in 0..through {
        fs::write(r.root.join(format!("t{i}.test.mjs")), body("mid.mjs")).unwrap();
    }
    r.run(&["warmup"], 0);
}

fn assert_all_current(v: &Value, files: usize) {
    let sel = &v["selection"];
    assert_eq!(sel["outcome"], "settled", "{sel}");
    assert_eq!(sel["result"], "pass", "{sel}");
    assert_eq!(
        sel["verdict"]["testFiles"].as_i64(),
        Some(files as i64),
        "{sel}"
    );
    assert_eq!(
        sel["verdict"]["byClass"]["current"].as_i64(),
        Some(files as i64),
        "{sel}"
    );
    for f in sel["testFiles"].as_array().unwrap() {
        assert_eq!(f["state"], "current", "{f}");
        assert_eq!(f["verdict"], "pass", "{f}");
    }
}

// Benchmark beta.5 benign steps: tierSize 4 runs the namesake and four
// readers; the rest went to catch-up and the wait settled stale at once.
#[test]
#[ignore = "requires pnpm install"]
fn a_source_wait_holds_and_promotes_readers_past_the_edit_tier() {
    let r = Repo::new();
    readers(&r, 8, 0);
    fs::write(r.root.join("lib.mjs"), "export const x = 1; // edited\n").unwrap();
    let v = r.status(&["--wait=60000", "lib.mjs"], 0);
    assert_all_current(&v, 9);
}

// 032-632: results that land during a look leave it without proof. Moving the
// readers up needs none: the daemon compares revision and key itself. The wait
// used to sleep a second first, and nothing ran meanwhile. Its verdict still
// comes only from a look that did not move.
#[test]
#[ignore = "requires pnpm install"]
fn readers_move_up_in_a_look_that_results_disturb() {
    let r = Repo::new();
    readers(&r, 8, 0);
    let relay = Relay::new(&r, |s| {
        (s.checkpoint == 2 || s.own) && s.pass < Duration::from_millis(3000)
    });
    fs::write(r.root.join("lib.mjs"), "export const x = 1; // edited\n").unwrap();
    let (child, _) = spawn_via(&r, &relay, &["--wait=60000", "lib.mjs"]);
    let (code, v, stderr) = finish(child);
    relay.drain();
    let why = format!("calls:{}\n{stderr}", relay.timeline());
    assert_eq!(code, Some(0), "{why}\n{v}");
    assert_all_current(&v, 9);
    let calls = relay.calls();
    let looks = |until: usize| {
        let before = calls[..until].iter();
        before
            .filter(|c| [STATUS, REFRESH].contains(&c.tag) && !c.own())
            .count()
    };
    let moves: Vec<_> = (0..calls.len())
        .filter(|&i| calls[i].body.contains("\"move-up\""))
        .collect();
    assert_eq!(moves.len(), 1, "{why}");
    assert_eq!(looks(moves[0]), 1, "{why}");
    let proof = calls.iter().rfind(|c| c.checkpoint_proof()).unwrap();
    assert!(!proof.moved && proof.success(), "{why}");
}

// Benchmark beta.5 broad step: past the promotion cap the wait moves up the
// direct importers and releases the rest from catch-up's 120 s quiet wait.
#[test]
#[ignore = "requires pnpm install"]
fn a_broad_source_wait_releases_catch_up_past_the_promotion_cap() {
    let r = Repo::new();
    readers(&r, 30, 31);
    fs::write(r.root.join("lib.mjs"), "export const x = 1; // edited\n").unwrap();
    let v = r.status(&["--wait=90000", "lib.mjs"], 0);
    assert_all_current(&v, 62);
}

// Review of R3 (spec 032 D15, 011 C15, 019 D6): a source wait only moves up
// fast readers already queued. A reader queued for a `manual` group is
// neither run nor held: the wait leaves it not current, never a pass.
#[test]
#[ignore = "requires pnpm install"]
fn a_source_wait_neither_runs_nor_holds_a_manual_group_reader() {
    let r = Repo::new();
    let config = r#"{"coverage":{"enabled":false},"nodeTest":[{"name":"app","include":["*.node.mjs"]}],"checks":[{"name":"suite","runner":"nodeTest","at":"manual"}]}"#;
    // The marker sits outside the worktree: writing it is no edit.
    fs::write(
        r.root.join("m.node.mjs"),
        "import test from 'node:test';import {appendFileSync} from 'node:fs';import {x} from './lib.mjs';\
         test('m',()=>{appendFileSync(new URL('../manual-ran.log',import.meta.url),'ran\\n');if(x!==1)throw Error('x')});\n",
    )
    .unwrap();
    readers_with(&r, 8, 0, config);
    // Warmup runs every group once.
    let marker = r.home.join("manual-ran.log");
    assert!(marker.exists());
    fs::remove_file(&marker).unwrap();
    fs::write(r.root.join("lib.mjs"), "export const x = 1; // edited\n").unwrap();
    // Baseline: once the daemon has taken the edit (a wait on the namesake
    // alone), the manual reader is left for its group's run, not run.
    let own = r.status(&["--wait=60000", "lib.test.mjs"], 0);
    assert_eq!(own["selection"]["result"], "pass", "{own}");
    let plain = r.status(&["lib.mjs"], 3);
    let manual = |v: &Value| {
        v["selection"]["testFiles"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["path"] == "m.node.mjs")
            .cloned()
            .unwrap()
    };
    assert_ne!(manual(&plain)["state"], "current", "{plain}");
    assert!(!marker.exists(), "the edit alone ran the manual reader");
    let started = std::time::Instant::now();
    let out = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .args(["status", "--json", "--wait=60000", "lib.mjs"])
        .output()
        .unwrap();
    let took = started.elapsed();
    let v = squeal_json::parse(&String::from_utf8(out.stdout).unwrap()).unwrap();
    let sel = &v["selection"];
    assert!(!marker.exists(), "the wait ran the manual reader: {sel}");
    assert_eq!(sel["result"], "pass", "{sel}");
    assert_eq!(out.status.code(), Some(0), "{sel}");
    assert_eq!(sel["verdict"]["testFiles"], 9, "{sel}");
    assert_eq!(sel["leftForPause"][0]["path"], "m.node.mjs");
    assert_eq!(sel["outcome"], "settled", "{sel}");
    assert!(
        took.as_secs() < 45,
        "held {took:?} for the manual reader: {sel}"
    );
    let files = sel["testFiles"].as_array().unwrap();
    assert_eq!(files.len(), 10, "{sel}");
    for f in files {
        if f["path"] == "m.node.mjs" {
            assert_eq!(f["state"], "pending", "{f}");
        } else {
            assert_eq!(f["state"], "current", "{f}");
            assert_eq!(f["verdict"], "pass", "{f}");
        }
    }
}
