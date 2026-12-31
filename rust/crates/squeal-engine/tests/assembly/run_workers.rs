//! 032-1310. A run is told how many test processes it may have when a grant
//! says so. An edit's run has no grant: its runner takes its own default, as
//! with 0.1.812, and not one process for each file.
use super::*;
use squeal_scheduler::Kind;

/// The real host, which notes of each run how many processes it was told and
/// how many files it has.
const HOST: &str = "import fs from 'node:fs';import {pathToFileURL} from 'node:url';
const push=process.stdin.push;let rest='';
process.stdin.push=function(chunk,...more){
  const lines=(rest+(chunk??'')).split('\\n');rest=lines.pop();
  for(const line of lines){
    const {m,a}=JSON.parse(line.slice(line.indexOf('{')));
    if(m==='run')fs.appendFileSync(`${import.meta.dirname}/runs`,`${a[1].workers??'none'} of ${a[0].length}\\n`);
  }
  return push.call(this,chunk,...more);
};
process.argv[1]=bundle;await import(pathToFileURL(bundle));";

const TESTS: usize = 4;

/// Four tests of one source. `body` is what each does besides.
fn engine(t: &Scratch, runner: &str, vitest: &str, config: &str, body: &str) -> WorktreeEngine {
    if runner == "vitest" {
        super::discovery::install(t);
        t.write(
            "vitest.config.mjs",
            &format!("export default {{test:{{cache:false,include:['t*.test.mjs']{vitest}}}}};"),
        );
    }
    t.write(
        "squeal.config.json",
        &format!(r#"{{{config}"baseline":{{"onStart":"lookup-then-run-missing"}},"coverage":{{"enabled":false}}}}"#),
    );
    t.write("n.mjs", "export default 1;");
    for n in 0..TESTS {
        t.write(
            &format!("t{n}.test.mjs"),
            &format!("import {{it}} from '{runner}';import fs from 'node:fs';import n from './n.mjs';it('t{n}',async()=>{{{body}}});"),
        );
    }
    let mut reg = t.reg();
    let bundle = squeal_json::Value::from(reg.cli.to_str().unwrap());
    reg.cli = t.0.join("host.mjs");
    fs::write(&reg.cli, format!("const bundle={bundle};\n{HOST}")).unwrap();
    WorktreeEngine::start(reg, Seed::default(), 0).unwrap()
}

fn runs(t: &Scratch) -> Vec<String> {
    let text = fs::read_to_string(t.0.join("runs")).unwrap_or_default();
    text.lines().map(str::to_owned).collect()
}

/// Every test has a result for the files as they are.
#[track_caller]
fn current(e: &mut WorktreeEngine, tests: usize) {
    until(|| {
        pump(e, 0);
        let s = e.status();
        assert!(s.problem.is_none(), "{s:?}");
        !s.running && s.files.iter().filter(|f| f.current).count() == tests
    });
}

/// What the runs of an edit were told, after the runs of the first results.
fn edited(t: &Scratch, e: &mut WorktreeEngine) -> Vec<String> {
    current(e, TESTS);
    let first = runs(t);
    assert!(!first.is_empty());
    assert!(first.iter().all(|r| !r.starts_with("none")), "{first:?}");
    t.write("n.mjs", "export default 2;");
    e.reconcile();
    until(|| {
        pump(e, 0);
        runs(t).len() > first.len()
    });
    current(e, TESTS);
    runs(t).split_off(first.len())
}

const NODE_TEST: &str = r#""nodeTest":[{"name":"app","include":["t*.test.mjs"]}],"#;

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_leaves_the_number_to_its_runner() {
    for (runner, config) in [("vitest", ""), ("node:test", NODE_TEST)] {
        let t = Scratch::new(if runner == "vitest" { "vitest" } else { "node" });
        let mut e = engine(&t, runner, "", config, "");
        assert_eq!(edited(&t, &mut e), ["none of 4"], "{runner}");
        e.shutdown().unwrap();
    }
}

/// An edit's run beside a batch has a Vitest of its own, which 0.1.812 starts
/// with `runner.tierSize`, however few files the edit reaches.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_beside_a_batch_has_the_size_of_a_tier() {
    let t = Scratch::new("beside");
    let body = "while(n===1&&fs.existsSync('../gate'))await new Promise(r=>setTimeout(r,10));";
    let mut e = engine(&t, "vitest", "", "", body);
    current(&mut e, TESTS);
    let first = runs(&t).len();
    fs::write(t.0.join("gate"), "").unwrap();
    let batch = e.status().files[0].file.clone();
    e.request_forced(std::slice::from_ref(&batch), 60_000)
        .unwrap();
    until(|| {
        pump(&mut e, 0);
        runs(&t).len() > first
    });
    t.write(
        "t3.test.mjs",
        "import {it} from 'vitest';it('edited',()=>{});",
    );
    e.reconcile();
    until(|| {
        pump(&mut e, 0);
        runs(&t).len() > first + 1
    });
    assert_eq!(e.active_tier().unwrap().kind, Kind::Batch);
    fs::remove_file(t.0.join("gate")).unwrap();
    current(&mut e, TESTS);
    assert_eq!(runs(&t)[first..], ["1 of 1", "4 of 1"]);
    e.shutdown().unwrap();
}

/// The most tests of the last `TESTS` that ran at the same time.
fn together(t: &Scratch) -> usize {
    let text = fs::read_to_string(t.0.join("times")).unwrap();
    let times: Vec<(u64, u64)> = (text.lines())
        .map(|l| l.split_once(' ').unwrap())
        .map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap()))
        .collect();
    let last = &times[times.len() - TESTS..];
    let at = |now: u64| last.iter().filter(|(a, b)| *a <= now && now < *b).count();
    last.iter().map(|(start, _)| at(*start)).max().unwrap()
}

/// It never was more than what the project's own configuration allows.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_smaller_number_of_the_projects_own_config_holds_for_an_edit() {
    let t = Scratch::new("own");
    let body = "const a=Date.now();await new Promise(r=>setTimeout(r,150));fs.appendFileSync('../times',`${a} ${Date.now()}\\n`)";
    let mut e = engine(&t, "vitest", ",maxWorkers:2", "", body);
    edited(&t, &mut e);
    assert!(together(&t) <= 2);
    e.shutdown().unwrap();
}

/// A group that somebody asks for runs without a grant. In TypeScript its
/// Vitest is started with the limits of the group (`laneInstanceWorkers`).
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_group_that_is_asked_for_has_its_own_number() {
    let group = |runner: &str, limits: &str| {
        format!(r#""checks":[{{"name":"suite","runner":"{runner}","at":"manual"{limits}}}],"#)
    };
    let node = format!("{NODE_TEST}{}", group("nodeTest", ""));
    for (name, runner, config, told) in [
        ("bare", "vitest", group("vitest", ""), "none of 4"),
        (
            "limits",
            "vitest",
            group("vitest", r#","limits":{"maxWorkers":1,"maxParallel":3}"#),
            "3 of 3",
        ),
        ("node", "node:test", node, "none of 4"),
    ] {
        let t = Scratch::new(name);
        let mut e = engine(&t, runner, "", &config, "");
        until(|| {
            pump(&mut e, 0);
            e.control().ready
        });
        assert_eq!(e.request_groups(&["suite".into()]).unwrap(), TESTS);
        current(&mut e, TESTS);
        assert_eq!(runs(&t)[0], told, "{name}");
        e.shutdown().unwrap();
    }
}
