//! 032-1318. A test writes its picture into a folder that Git ignores, and looks
//! at it. Its failure is told, and no result of it is saved.
use super::repo::Repo;
use std::{
    fs,
    time::{Duration, Instant},
};

const D: &str = "d.test.mjs";

/// `works` fails after `ms`, beside `other`. Each run that ends leaves a line in `ends`.
fn repo(ms: u32) -> Repo {
    let r = Repo::new();
    r.only_vitest("globals:true,testTimeout:30000", "");
    r.put(".gitignore", "node_modules/\nout/\n");
    fs::create_dir(r.root.join("out")).unwrap();
    r.put("out/old", "");
    let shot =
        "const p='out/shot-'+process.hrtime.bigint();fs.writeFileSync(p,'1');fs.readFileSync(p);";
    let wait = format!("await new Promise((r)=>setTimeout(r,{ms}));");
    let end = "fs.appendFileSync('../ends','x');throw Error('ouch')";
    r.put(
        D,
        &format!("import fs from 'node:fs';test('works',async()=>{{{shot}{wait}{end}}});test('other',()=>{{}});"),
    );
    r
}

/// A folder that each run makes anew, and one that a program of the test fills.
const CLEAN: &str = "fs.rmSync('out/d',{recursive:true,force:true});fs.mkdirSync('out/d');fs.writeFileSync('out/d/a',''+Date.now());fs.readFileSync('out/d/a');";
const CHILD: &str = "fs.mkdirSync('out/d',{recursive:true});execFileSync('/bin/sh',['-c','date +%N > out/d/a']);fs.readFileSync('out/d/a');";
const MANUAL: &str = r#"{"coverage":{"enabled":false},"checks":[{"name":"browser","runner":"vitest","at":"manual"}]}"#;

/// As `repo`, and it fails for what `src.mjs` says.
fn imports(shape: &str, config: &str, ms: u32) -> Repo {
    let r = repo(ms);
    r.put("squeal.config.json", config);
    r.put("src.mjs", "export const ok=false;");
    r.put(
        D,
        &format!("import fs from 'node:fs';import{{execFileSync}}from'node:child_process';import{{ok}}from'./src.mjs';test('works',async()=>{{{shape}await new Promise((r)=>setTimeout(r,{ms}));fs.appendFileSync('../ends','x');if(!ok)throw Error('ouch')}});"),
    );
    r
}

fn ends(r: &Repo) -> usize {
    fs::read(r.root.join("../ends")).map_or(0, |all| all.len())
}

/// The first plain status that says `part`, or the last one in 15 s.
fn status_with(r: &Repo, part: &str) -> String {
    let end = Instant::now() + Duration::from_secs(15);
    loop {
        // Before the first daemon has a store this says so, and fails.
        let out = r.cmd(env!("CARGO_BIN_EXE_squeal")).arg("status").output();
        let text = String::from_utf8_lossy(&out.unwrap().stdout).into_owned();
        if text.contains(part) || Instant::now() > end {
            return text;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
#[ignore = "requires pnpm install"]
fn a_failure_beside_an_unknown_test_is_told() {
    let r = repo(0);
    let wait = ["--wait", "30000"];
    for args in [
        &["run", "tests", D][..],
        &["run", "tests"],
        &["run", "--all"],
    ] {
        let text = r.cli(&[args, &wait].concat(), 1);
        for part in ["ouch", "1 known failure", "1 failure in this run"] {
            assert!(text.contains(part), "{args:?} {part}: {text}");
        }
    }
    let named = ["status", "--wait", "30000", D];
    for args in [&named[..], &["status"]] {
        let text = r.cli(args, if args.len() > 1 { 3 } else { 0 });
        for part in ["FAIL  ", "works", "ouch", "at d.test.mjs:"] {
            assert!(text.contains(part), "{part}: {text}");
        }
        assert!(!text.contains("PASS"), "{text}");
    }
    let text = r.cli(&named, 3);
    assert!(
        text.contains("failed, which is not a saved result"),
        "{text}"
    );
}

/// 032-1333. The first failure is the answer, as on the stable release. The runs
/// after it only look whether the result can be saved.
#[test]
#[ignore = "requires pnpm install"]
fn a_run_answers_with_the_first_failure() {
    let config = MANUAL;
    for (shape, config, args) in [
        (CLEAN, config, &["run", "browser", D][..]),
        (CHILD, config, &["run", "browser"]),
        (CLEAN, "{}", &["run", "tests", D]),
        (CHILD, "{}", &["run", "--all"]),
    ] {
        let r = imports(shape, config, 1500);
        let text = r.cli(&[args, &["--wait", "30000"]].concat(), 1);
        assert_eq!(ends(&r), 1, "{args:?}: {text}");
        for part in ["ouch", "1 known failure"] {
            assert!(text.contains(part), "{args:?} {part}: {text}");
        }
    }
}

/// 032-1333. The last run failed, and nothing has changed since.
#[test]
#[ignore = "requires pnpm install"]
fn a_told_failure_is_a_known_one() {
    let r = repo(0);
    r.cli(&["run", "tests", D, "--wait", "30000"], 1);
    r.cli(&["status", "--wait", "30000", D], 3);
    let text = r.cli(&["status"], 0);
    assert!(text.contains("Known failures: 1 "), "{text}");
    assert!(!text.contains("Earlier failures"), "{text}");
    let text = r.cli(&["status", D], 3);
    assert!(text.contains("known failures 1"), "{text}");
}

/// 032-1333. The program of the test wrote a file that the test reads, so the next
/// run would have other inputs. That is no reason to call the failure an earlier
/// one. An edit is.
#[test]
#[ignore = "requires pnpm install"]
fn a_told_failure_is_known_until_an_edit() {
    let r = imports(CHILD, MANUAL, 0);
    for _ in 0..2 {
        r.cli(&["run", "browser", "--wait", "30000"], 1);
        // Also after the runs that look whether it can be saved.
        let text = status_with(&r, "Known failures: 1 ");
        assert!(text.contains("Known failures: 1 "), "{text}");
        assert!(!text.contains("Earlier failures"), "{text}");
    }
    r.put("src.mjs", "export const ok = false;");
    let text = status_with(&r, "Earlier failures: 1 ");
    assert!(text.contains("Known failures: 0"), "{text}");
}

/// 032-1333. While another test still runs, an edit repairs what failed. Then the
/// failure from before the edit is no answer.
#[test]
#[ignore = "requires pnpm install"]
fn a_told_failure_is_no_answer_after_an_edit() {
    let config =
        r#"{"coverage":{"enabled":false},"nodeTest":[{"name":"slow","include":["slow.mjs"]}]}"#;
    let r = imports(CLEAN, config, 0);
    r.put("slow.mjs", "import fs from 'node:fs';import {test} from 'node:test';test('slow',async()=>{while(!fs.existsSync(process.cwd()+'/../go'))await new Promise((r)=>setTimeout(r,50))});");
    let body = fs::read_to_string(r.root.join(D)).unwrap();
    // As slow as it takes to be still running when the other test ends.
    let late = body.replace(
        "if(!ok)",
        "if(ok)await new Promise((r)=>setTimeout(r,4000));if(!ok)",
    );
    r.put(D, &late);
    let (code, text) = std::thread::scope(|scope| {
        let run = scope.spawn(|| {
            let all = ["run", "--all", "--wait", "40000"];
            let out = r.cmd(env!("CARGO_BIN_EXE_squeal")).args(all).output();
            let out = out.unwrap();
            (
                out.status.code(),
                String::from_utf8_lossy(&out.stdout).into_owned(),
            )
        });
        let text = status_with(&r, "Known failures: 1 ");
        assert!(text.contains("Known failures: 1 "), "{text}");
        r.put("src.mjs", "export const ok = true;");
        let end = Instant::now() + Duration::from_secs(15);
        while ends(&r) < 2 && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(50));
        }
        r.put("../go", "");
        run.join().unwrap()
    });
    assert!(!text.contains("ouch") && !text.contains("FAIL"), "{text}");
    assert_eq!(code, Some(3), "{text}");
}
