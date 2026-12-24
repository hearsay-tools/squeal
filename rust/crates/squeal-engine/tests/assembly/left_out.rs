//! 032-583. A file that Squeal leaves out on purpose does not stop the others.
use super::*;
use std::collections::BTreeSet;

const ALL: &str =
    r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#;
const WITHOUT_B: &str = r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},"vitest":{"exclude":["b.test.mjs"]}}"#;

/// `a.test.mjs`, `b.test.mjs` and the real Vitest.
fn two(name: &str, policy: &str) -> Scratch {
    let t = Scratch::new(name);
    scratch::project(&t, "", &[], &[], "");
    t.write("b.test.mjs", "import {it} from 'vitest';it('b',()=>{});");
    t.write("squeal.config.json", policy);
    t
}

/// The files that got a result until the engine has nothing left to do.
fn rest(e: &mut WorktreeEngine) -> Vec<String> {
    let mut ran = vec![];
    until(|| {
        if let Some(batch) = pump(e, 0) {
            for f in batch.files {
                assert_eq!(f.decision, Decision::Accepted);
                ran.push(f.file.path);
            }
        }
        let s = e.status();
        assert_eq!((&s.problem, &s.last_loss), (&None, &None));
        s.ready && !s.running && s.files.iter().all(|f| f.current)
    });
    ran.sort();
    ran
}
fn listed(e: &WorktreeEngine) -> BTreeSet<String> {
    let files = e.status().files.into_iter();
    files.map(|f| f.file.path).collect()
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_file_the_setting_leaves_out_does_not_stop_the_others() {
    let t = two("setting", WITHOUT_B);
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    assert_eq!(rest(&mut e), ["a.test.mjs"]);
    let hosts = e.status().hosts;
    // An edit of it runs nothing. An edit of the other one runs that one.
    t.write("b.test.mjs", "import {it} from 'vitest';it('c',()=>{});");
    e.reconcile();
    assert!(rest(&mut e).is_empty());
    t.write("a.test.mjs", "import {it} from 'vitest';it('c',()=>{});");
    e.reconcile();
    assert_eq!(rest(&mut e), ["a.test.mjs"]);
    assert_eq!(listed(&e), BTreeSet::from(["a.test.mjs".into()]));
    assert_eq!(e.status().hosts, hosts);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_typecheck_file_does_not_stop_the_others() {
    let t = two("types", ALL);
    t.write("c.test-d.ts", "");
    t.write(
        "vitest.config.mjs",
        "export default {test:{cache:false,include:['*.test.mjs'],typecheck:{enabled:true,include:['*.test-d.ts']}}};",
    );
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    assert_eq!(rest(&mut e), ["a.test.mjs", "b.test.mjs"]);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn the_setting_comes_and_goes_under_a_running_engine() {
    let t = two("comes", ALL);
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    assert_eq!(rest(&mut e), ["a.test.mjs", "b.test.mjs"]);
    let all = listed(&e);
    for _ in 0..2 {
        t.write("squeal.config.json", WITHOUT_B);
        e.reconcile();
        until(|| {
            pump(&mut e, 0);
            e.status().ready && listed(&e) != all
        });
        assert!(rest(&mut e).is_empty());
        t.write("squeal.config.json", ALL);
        e.reconcile();
        until(|| {
            pump(&mut e, 0);
            e.status().ready && listed(&e) == all
        });
        rest(&mut e);
    }
    e.shutdown().unwrap();
}

/// The runner behind a remote lane, which carries the reasons by itself.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_remote_lane_lists_the_others_too() {
    let config = WITHOUT_B.strip_suffix('}').unwrap();
    let config = format!(r#"{config},"remote":{{"alwaysLocal":["**/*.test.mjs"]}}}}"#);
    let t = two("lane", &config);
    let mut e = remote::loopback(&t, "vitest", "local");
    assert_eq!(rest(&mut e), ["a.test.mjs"]);
    assert_eq!(e.status_view().omitted(), Some(1));
    e.shutdown().unwrap();
}

/// The same host, but it does not say why it left the file out.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_file_missing_for_no_reason_still_stops_them() {
    let t = two("no-reason", WITHOUT_B);
    let real = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../plugins/claude-code/dist/cli/squeal.mjs"
    );
    let cli = t.0.join("squeal.mjs");
    let body = r#"const write=process.stdout.write.bind(process.stdout);
process.stdout.write=(text,...rest)=>write(String(text).replace(/"leftOut":\{[^}]*\},/g,''),...rest);
process.argv[1]='REAL';await import('REAL');"#;
    fs::write(&cli, body.replace("REAL", real)).unwrap();
    let reg = t.reg_cli("/usr/bin/git".into(), cli);
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    until(|| {
        assert!(pump(&mut e, 0).is_none());
        e.status().problem.is_some()
    });
    assert_eq!(
        e.status().problem.as_deref(),
        Some("host omitted test files")
    );
    e.shutdown().unwrap();
}
