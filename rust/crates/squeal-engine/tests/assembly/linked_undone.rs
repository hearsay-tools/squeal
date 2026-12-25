//! 032-613: a file of a linked folder that a run finds changed, though the
//! folder holds the same as before it: saved and undone meanwhile, or written
//! again by the tests as it was. And a Vitest configuration that imports one.
use super::linked_folders::{npm, package, with_vitest, write};
use super::linked_modules::{Clock, node_test};
use super::linked_saves::{RIGHT, Session};
use super::*;
use Outcome::{Fail, Pass};
use squeal_engine::outcomes::Decision;

const BROKEN: &str = "export default 2;";

/// It loads `dep/late.js` when it runs. If `../undo` exists, that has its text
/// meanwhile, as if somebody saved it and took it back.
const UNDONE: &str = "import fs from 'node:fs';import {test} from 'node:test';import 'dep';\
    test('works',async()=>{const late='../dep/late.js',undo='../undo',name='dep/late.js';\
    const was=fs.readFileSync(late),some=fs.existsSync(undo);\
    if(some){fs.writeFileSync(late,fs.readFileSync(undo));fs.rmSync(undo)}\
    const n=(await import(name)).default;if(some)fs.writeFileSync(late,was);\
    if(n!==1)throw Error('wrong')});";

/// Right to broken and back in one run, then the other way round.
fn undone(t: &Scratch, name: &str, text: &str) {
    package(&t.0.join("dep"), "dep", RIGHT);
    npm(&t.0.join("repo"), "dep");
    t.write(name, text);
    for (stands, meanwhile, wanted) in [(RIGHT, BROKEN, Pass), (BROKEN, RIGHT, Fail)] {
        write(&t.0.join("dep/late.js"), stands);
        write(&t.0.join("undo"), meanwhile);
        let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        let mut clock = Clock::new();
        clock.ends(&mut e, &wanted);
        assert!(!t.0.join("undo").exists());
        // Once more in the same daemon, now after a save in the package.
        write(&t.0.join("undo"), meanwhile);
        write(&t.0.join("dep/other.js"), stands);
        clock.pass();
        until(|| {
            pump(&mut e, clock.now());
            !t.0.join("undo").exists()
        });
        clock.ends(&mut e, &wanted);
        e.shutdown().unwrap();
        write(&t.0.join("dep/other.js"), "");
    }
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_save_that_is_undone_in_the_same_run_is_in_no_result_of_node_test() {
    undone(&node_test("undone-node"), "a.test.mjs", UNDONE);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn nor_of_vitest() {
    let text = UNDONE.replace("'node:test'", "'vitest'");
    undone(&with_vitest("undone-vitest"), "a.spec.mjs", &text);
}

/// The run reads nothing that its walk does not name, so it is judged without a
/// new listing (032-602). The look at its folders comes all the same.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn nor_where_a_run_is_saved_without_a_listing() {
    let t = node_test("undone-quick");
    package(&t.0.join("dep"), "dep", RIGHT);
    npm(&t.0.join("repo"), "dep");
    t.write("a.test.mjs", UNDONE);
    write(&t.0.join("dep/late.js"), RIGHT);
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let clock = Clock::new();
    clock.ends(&mut e, &Pass);
    for (n, undone) in [(1, false), (2, true)] {
        if undone {
            write(&t.0.join("undo"), BROKEN);
        }
        t.write("a.test.mjs", &format!("{UNDONE}//{n}"));
        until(|| {
            pump(&mut e, clock.now());
            e.control().running
        });
        let keyed = e.key_steps();
        let batch = result(&mut e, clock.now());
        assert_eq!(e.key_steps(), keyed, "no listing before the result");
        let refused = batch.files[0].decision != Decision::Accepted;
        assert_eq!(refused, undone, "{:?}", batch.files[0].decision);
    }
    assert!(!t.0.join("undo").exists());
    clock.ends(&mut e, &Pass);
    e.shutdown().unwrap();
}

/// The package writes a file each time it is loaded, always with the text that
/// it has. The first result takes two runs. After that it costs nothing.
fn same_text(t: &Scratch) {
    let index = "import fs from 'node:fs';const at=new URL('./dist/same.js',import.meta.url);\
        const text=String(fs.readFileSync(at));fs.writeFileSync(at,text);\
        export default text==='broken'?2:1;";
    write(&t.0.join("dep/dist/same.js"), "built");
    let mut s = Session::new(t, index, 5.0);
    s.until(Pass, 40.0);
    assert_eq!((s.runs.len(), s.refused, s.refused_other), (2, 1, 0));
    s.tick = 10.0;
    assert_eq!(s.quiet(1_800.0), 0, "runs in a quiet half hour");
    s.tick = 1.0;
    let name = s.a().unwrap().file.path.clone();
    let text = fs::read_to_string(t.0.join("repo").join(&name)).unwrap();
    for n in 1..4 {
        t.write(&name, &format!("{text}//{n}"));
        assert_eq!((s.quiet(60.0), s.says()), (1, Some(Pass)));
    }
    // It is still an input like any other.
    s.save("dist/same.js", "broken");
    s.until(Fail, 40.0);
    s.save("dist/same.js", "built");
    s.until(Pass, 40.0);
    assert_eq!((s.runs.len(), s.refused), (7, 1));
    s.e.shutdown().unwrap();
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_package_that_writes_the_same_again_has_a_result_after_two_runs_of_node_test() {
    same_text(&node_test("same-node"));
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn and_of_vitest() {
    same_text(&with_vitest("same-vitest"));
}

/// The configuration hands the package's value to the test. If `../save`
/// exists, that is the package's text right after it was loaded.
fn configured(name: &str) -> Scratch {
    let t = with_vitest(name);
    t.write(
        "vitest.config.mjs",
        "import fs from 'node:fs';import n from 'dep';\
         try{const text=fs.readFileSync('../save');fs.rmSync('../save');\
         fs.writeFileSync('../dep/index.js',text)}catch{}\
         export default {define:{N:n},test:{include:['*.spec.mjs']}};",
    );
    t.write(
        "a.spec.mjs",
        "import {expect,it} from 'vitest';import 'dep';import './n.mjs';it('v',()=>expect(N).toBe(1));",
    );
    t.write("n.mjs", "");
    package(&t.0.join("dep"), "dep", RIGHT);
    npm(&t.0.join("repo"), "dep");
    t
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_save_in_the_package_and_then_one_in_the_app_reach_the_vitest_configuration() {
    let t = configured("configured-both");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let clock = Clock::new();
    clock.ends(&mut e, &Pass);
    // No look at the folder in between: the app's save finds both.
    for (n, text, wanted) in [(1, BROKEN, Fail), (2, RIGHT, Pass), (3, BROKEN, Fail)] {
        write(&t.0.join("dep/index.js"), text);
        t.write("n.mjs", &format!("//{n}"));
        clock.ends(&mut e, &wanted);
    }
    e.shutdown().unwrap();
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn so_does_a_save_right_after_the_first_start() {
    let t = configured("configured-first");
    write(&t.0.join("save"), BROKEN);
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    Clock::new().ends(&mut e, &Fail);
    assert!(!t.0.join("save").exists());
    e.shutdown().unwrap();
}
