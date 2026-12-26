use super::*;

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn broad_edit_keeps_direct_namesake_and_four_then_wakes_backlog() {
    let t = Scratch::new("broad");
    let body =
        "import {it} from 'vitest'; import n from './n.mjs'; it('n',()=>{if(!n)throw Error()});";
    for i in 0..52 {
        t.write(&format!("c{i:02}.test.mjs"), body);
    }
    t.write("n.test.mjs", body);
    // An unreached namesake does not count. Only the bare source's two direct
    // readers are exempt. Even a lexically earlier transitive reader waits.
    t.write(
        "other.test.mjs",
        "import {it} from 'vitest'; it('unrelated',()=>{});",
    );
    t.write("other.mjs", "export default 1;");
    for name in ["y", "z"] {
        t.write(
            &format!("{name}.test.mjs"),
            &body.replace("./n.mjs", "./other.mjs"),
        );
    }
    t.write("mid.mjs", "export {default} from './n.mjs'");
    t.write("0.test.mjs", &body.replace("./n.mjs", "./mid.mjs"));
    let mut e = start(&t);
    ready(&mut e);
    t.write("other.mjs", "export default 2;");
    t.write("c51.test.mjs", &format!("{body}\n// edited"));
    t.write("n.mjs", "export default 2;");
    assert!(!e.confirm_inputs(1000).unwrap());
    ready(&mut e);
    let mut first = Vec::new();
    while first.len() < 8 {
        until(|| {
            pump(&mut e, 0);
            e.active_tier().is_some()
        });
        assert_eq!(e.active_tier().unwrap().kind, Kind::Edit);
        first.extend(result(&mut e, 0).files.into_iter().map(|r| r.file.path));
    }
    // Edited test, namesake, two bare direct importers, four other direct importers.
    first.sort();
    assert_eq!(
        first,
        [
            "a.test.mjs",
            "c00.test.mjs",
            "c01.test.mjs",
            "c02.test.mjs",
            "c51.test.mjs",
            "n.test.mjs",
            "y.test.mjs",
            "z.test.mjs"
        ]
    );
    ready(&mut e);
    let pending: Vec<_> = e
        .status()
        .files
        .into_iter()
        .filter(|f| (f.file.path.starts_with('c') || f.file.path == "0.test.mjs") && !f.current)
        .map(|f| f.file)
        .collect();
    assert_eq!(pending.len(), 49);
    // Do not advance the clock to the two-minute catch-up deadline.
    e.request_backlog(&pending).unwrap();
    until(|| {
        e.step_with(
            0,
            1000,
            |ask| {
                assert_eq!(ask.kind, Kind::Backlog);
                Some(Grant::local(3))
            },
            |_| {},
        )
        .unwrap();
        e.active_tier().is_some()
    });
    assert_eq!(e.active_tier().unwrap().files.len(), 49);
    e.shutdown().unwrap();
}

/// 032-907. None has the name of the edited file, so all are the edit's work.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn very_many_importers_of_an_edited_file_share_runs() {
    let t = Scratch::new("many");
    let body =
        "import {it} from 'vitest'; import n from './n.mjs'; it('n',()=>{if(!n)throw Error()});";
    for i in 0..60 {
        t.write(&format!("c{i:02}.test.mjs"), body);
    }
    t.write("n.mjs", "export default 1;");
    let mut e = start(&t);
    ready(&mut e);
    let mut edit = |n: u32| {
        t.write("n.mjs", &format!("export default {n};"));
        assert!(!e.confirm_inputs(1000).unwrap());
        ready(&mut e);
        let mut runs = vec![];
        while runs.iter().sum::<usize>() < 60 {
            until(|| {
                e.step_with(0, 1000, |ask| Some(Grant::local(ask.want.min(4))), |_| {})
                    .unwrap();
                e.active_tier().is_some()
            });
            runs.push(result(&mut e, 0).files.len());
        }
        runs
    };
    // For the first edit no file has a known time: the first four show one.
    for n in [2, 3] {
        let runs = edit(n);
        assert_eq!(runs[0], 4, "{runs:?}");
        assert!(runs.len() <= 6, "{runs:?}");
    }
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn bare_direct_failure_does_not_wait_for_catch_up() {
    let t = Scratch::new("bare");
    install(&t);
    t.write("squeal.config.json", r#"{"coverage":{"enabled":false}}"#);
    t.write(
        "vitest.config.mjs",
        "export default {test:{cache:false,isolate:false,include:['*.test.mjs']}};",
    );
    t.write("mid.mjs", "export {default} from './n.mjs'");
    for name in ['a', 'b', 'c', 'd'] {
        t.write(
            &format!("{name}.test.mjs"),
            "import {it,expect} from 'vitest'; import n from './mid.mjs'; it('ok',()=>expect(n).toBeTruthy())",
        );
    }
    t.write(
        "z.test.mjs",
        "import {it,expect} from 'vitest'; import n from './n.mjs'; it('one',()=>expect(n).toBe(1))",
    );
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    e.hold_until(Some(u64::MAX));
    ready(&mut e);
    assert_eq!(e.control().files, 5);
    t.write("n.mjs", "export default 2;");
    assert!(!e.confirm_inputs(1000).unwrap());
    ready(&mut e);
    e.hold_until(None);
    let first = result(&mut e, 0);
    assert!(first.files.iter().any(|r| r.file.path == "z.test.mjs"
        && r.decision == Decision::Accepted
        && r.states.iter().any(|s| s.outcome == Outcome::Fail)));
    // The four transitive readers still get the whole short-file budget.
    let mut paths: Vec<_> = first.files.into_iter().map(|r| r.file.path).collect();
    paths.extend(result(&mut e, 0).files.into_iter().map(|r| r.file.path));
    paths.sort();
    assert_eq!(
        paths,
        [
            "a.test.mjs",
            "b.test.mjs",
            "c.test.mjs",
            "d.test.mjs",
            "z.test.mjs"
        ]
    );
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn declared_runtime_reader_does_not_wait_for_catch_up() {
    let t = Scratch::new("declared");
    install(&t);
    // Spare edit slots can take catch-up files. Give the reader just one slot.
    t.write(
        "squeal.config.json",
        r#"{"inputs":["data.txt"],"observe":{"runtimeInputs":true},"runner":{"tierSize":1},
            "baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#,
    );
    t.write(
        "vitest.config.mjs",
        "export default {test:{cache:false,isolate:false,include:['*.test.mjs']}};",
    );
    t.write("data.txt", "1");
    t.write(
        "a.test.mjs",
        "import {it,expect} from 'vitest'; import {readFileSync} from 'node:fs';
         it('read',()=>expect(readFileSync('data.txt','utf8')).toBe('1'));",
    );
    t.write(
        "control.test.mjs",
        "import {it} from 'vitest'; it('declared only',()=>{});",
    );
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    ready(&mut e);
    assert_eq!(e.control().files, 2);
    until(|| {
        pump(&mut e, 0);
        e.status().files.iter().all(|f| f.current)
    });
    t.write("data.txt", "2");
    assert!(!e.confirm_inputs(1000).unwrap());
    ready(&mut e);

    // Let the scheduler dispatch without a wait or backlog request.
    pump(&mut e, 0);
    let now = if e.active_tier().is_some() {
        0
    } else {
        120_001
    };
    let first = result(&mut e, now);
    assert!(first.files.iter().any(|r| r.file.path == "a.test.mjs"
        && r.decision == Decision::Accepted
        && r.states.iter().any(|s| s.outcome == Outcome::Fail)));
    assert_eq!(now, 0, "runtime reader failed only at catch-up");
    assert_eq!(first.files.len(), 1);
    pump(&mut e, 119_999);
    assert!(
        e.status()
            .files
            .iter()
            .any(|f| f.file.path == "control.test.mjs"
                && !f.current
                && f.phase == Some(Phase::Queued))
    );
    let catch_up = result(&mut e, 120_001);
    assert_eq!(catch_up.files.len(), 1);
    assert_eq!(catch_up.files[0].file.path, "control.test.mjs");
    assert_eq!(catch_up.files[0].decision, Decision::Accepted);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_new_path_beside_an_edit_leaves_its_cut_as_it_is() {
    let t = Scratch::new("relist");
    for name in ["n", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k"] {
        t.write(&format!("{name}.test.mjs"), "import {it} from 'vitest'; import n from './n.mjs'; it('n',()=>{if(!n)throw Error()});");
    }
    let mut e = start(&t);
    ready(&mut e);
    // Adding a path lists everything again, and the runner is asked after it.
    t.write("new.mjs", "export default 0;");
    t.write("n.mjs", "export default 2;");
    assert!(!e.confirm_inputs(1000).unwrap());
    ready(&mut e);
    let run = |e: &mut WorktreeEngine, kind, count| {
        let mut files = vec![];
        while files.len() < count {
            until(|| {
                pump(e, 0);
                e.active_tier().is_some()
            });
            assert_eq!(e.active_tier().unwrap().kind, kind);
            for r in result(e, 0).files {
                assert_eq!(r.decision, Decision::Accepted);
                files.push(r.file.path);
            }
        }
        files.sort();
        files.concat().replace(".test.mjs", " ")
    };
    // Its namesake and four others, and three more in the places that the second
    // run has left. The rest waits for quiet or a request.
    assert_eq!(run(&mut e, Kind::Edit, 8), "a b c d e f g n ");
    ready(&mut e);
    let files = e.status().files.into_iter();
    let rest = files.filter(|f| f.phase == Some(Phase::Queued));
    let rest: Vec<_> = rest.map(|f| f.file).collect();
    assert_eq!(rest.len(), 4);
    e.request_backlog(&rest).unwrap();
    assert_eq!(run(&mut e, Kind::Backlog, 4), "h i j k ");
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn check_ignore_edit_withdraws_a_settled_pass_without_a_drain() {
    use std::os::unix::fs::PermissionsExt;

    let t = Scratch::new("ignore");
    t.write(
        "squeal.config.json",
        r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"inputs":["missing.txt"],
        "baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#,
    );
    let mut reg = t.reg();
    let env = &reg.env;
    let input = env.root().join("n.mjs");
    fs::File::open(&input)
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH + Duration::from_secs(1))
        .unwrap();
    assert!(
        Command::new(env.git())
            .current_dir(env.root())
            .args(["add", "."])
            .status()
            .unwrap()
            .success()
    );
    t.write(
        ".git/wrapped",
        r#"#!/bin/sh
set -e
if [ "$1" = check-ignore ] && [ -f .git/edit ]; then printf 'export default 2;' >n.mjs; fi
exec /usr/bin/git "$@"
"#,
    );
    let git = env.root().join(".git/wrapped");
    fs::set_permissions(&git, fs::Permissions::from_mode(0o700)).unwrap();
    reg.env = WorktreeEnv::new(
        env.root().into(),
        env.temp().into(),
        env.home().into(),
        git,
        Some(env.session_node().unwrap().into()),
        env.vars().clone(),
    )
    .unwrap();
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    assert_eq!(
        result(&mut e, 10_000).files[0].states[0].outcome,
        Outcome::Pass
    );
    assert!(e.confirm_inputs(11_000).unwrap());
    assert!(e.status().files[0].current);
    t.write(".git/edit", "");
    let ready = e.confirm_inputs(11_001).unwrap();
    assert_eq!(fs::read_to_string(input).unwrap(), "export default 2;");
    assert_eq!(
        (ready, e.status().files[0].current, e.pending_pass_changed()),
        (false, false, true)
    );
    e.shutdown().unwrap();
}
