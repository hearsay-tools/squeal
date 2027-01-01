//! 032-1366. What a configuration writes at each load must not load it again.
use super::*;

/// The test passes while the configuration sets no word.
fn fixture(name: &str, code: &str) -> Scratch {
    let config = format!(
        "import fs from 'node:fs';{code}export default {{test:{{include:['*.spec.mjs']}}}};"
    );
    let t = project(name, "vitest", ("", &config, "process.env.WORD_1366"));
    fs::create_dir_all(t.0.join("repo/data")).unwrap();
    t
}
/// Results, and then nothing more: at most so many processes, and runs.
fn rests(name: &str, t: &Scratch, most: (usize, usize)) {
    let mut live = Live::start(t);
    let (start, mut last, mut runs) = (Instant::now(), Instant::now(), 0);
    while last.elapsed() < Duration::from_secs(2) && start.elapsed() < Duration::from_secs(15) {
        let started = live.2.len();
        if live.step().is_some() {
            (runs, last) = (runs + 1, Instant::now());
        }
        if live.2.len() > started {
            last = Instant::now();
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    let (started, took) = (live.2.len(), last.elapsed());
    eprintln!("{name}: {started} processes, {runs} runs, {took:?}");
    live.ends(&Outcome::Pass);
    assert!(started <= most.0 && runs <= most.1, "{name}: {:?}", live.2);
    assert_eq!((live.rest(), live.2.len()), (0, started), "{name}");
    live.0.shutdown().unwrap();
}

/// In a worktree that was never listed. A file as it was, written anew at each
/// load, started Vitest again without end, and no test ever had a result.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn the_same_file_at_each_load() {
    for (name, code) in [
        ("over", "fs.writeFileSync('data/made.json','x');"),
        (
            "renamed",
            "fs.writeFileSync('data/tmp','x');fs.renameSync('data/tmp','data/made.json');",
        ),
        (
            "anew",
            "fs.rmSync('data/made.json',{force:true});fs.writeFileSync('data/made.json','x');",
        ),
        (
            "folder",
            "fs.rmSync('data/gen',{recursive:true,force:true});fs.mkdirSync('data/gen');fs.writeFileSync('data/gen/made.json','x');",
        ),
    ] {
        let t = fixture(name, code);
        // One as its name comes, and one as it is first written again.
        rests(name, &t, (3, 1));
        // Listed before, by another process.
        rests(&format!("{name} again"), &t, (2, 1));
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_file_with_other_bytes_at_each_load() {
    let t = fixture(
        "stamp",
        "fs.writeFileSync('data/made.json',String(process.hrtime.bigint()));",
    );
    rests("stamp", &t, (2, 2));
    rests("stamp again", &t, (2, 2));
}

/// And a test reads it: the same bytes, and others at each load.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_file_that_a_test_reads_too() {
    for (name, bytes) in [
        ("read", "'1'"),
        ("read stamp", "String(process.hrtime.bigint())"),
    ] {
        for (how, test) in [
            (
                "fs",
                "import fs from 'node:fs';import {it} from 'vitest';it('v',()=>{fs.readFileSync('data/made.mjs')});",
            ),
            (
                "import",
                "import {it} from 'vitest';import './data/made.mjs';it('v',()=>{});",
            ),
        ] {
            let t = fixture(name, &format!("fs.writeFileSync('data/made.mjs',{bytes});"));
            t.write("a.spec.mjs", test);
            rests(&format!("{name} {how}"), &t, (3, 3));
            rests(&format!("{name} {how} again"), &t, (3, 3));
        }
    }
}
