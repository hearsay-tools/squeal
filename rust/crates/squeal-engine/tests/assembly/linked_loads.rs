//! 032-613: a save in a linked folder within the milliseconds around the moment
//! in which Vitest loads the file. A Vite plugin of the worktree makes it.
use super::linked_folders::{npm, package, with_vitest, write};
use super::linked_modules::Clock;
use super::*;
use Outcome::{Fail, Pass};
use squeal_engine::outcomes::Decision;
use std::os::unix::fs::symlink;

const RIGHT: &str = "export default 1;";
const BROKEN: &str = "export default 2;";

/// `../save` holds how it goes: before the load or so many milliseconds after,
/// the end of the file's name, and its new text.
const PLUGIN: &str = "import fs from 'node:fs';\
    const save=async(when,id)=>{let s;try{s=JSON.parse(fs.readFileSync('../save'))}catch{return}\
    if((s.before===undefined)===(when==='load')||!id.endsWith(s.file))return;fs.rmSync('../save');\
    await new Promise(r=>setTimeout(r,s.after??0));fs.writeFileSync(id,s.text)};\
    export default {plugins:[{name:'save',enforce:'pre',load:id=>save('load',id),\
    transform:(_,id)=>save('transform',id)}],test:{include:['*.spec.mjs']}};";

fn start(name: &str, vitest: &str, index: &str) -> (Scratch, WorktreeEngine, Clock) {
    let t = with_vitest(&format!("{name}-{vitest}"));
    let link = t.0.join("node_modules/vitest");
    fs::remove_file(&link).unwrap();
    let real = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/");
    symlink(format!("{real}{vitest}"), link).unwrap();
    t.write("vitest.config.mjs", PLUGIN);
    package(&t.0.join("dep"), "dep", index);
    npm(&t.0.join("repo"), "dep");
    let e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    (t, e, Clock::new())
}

/// The runner starts again, since a save moved the folder, and loads `file` for
/// its listing. It is broken `after` that, before anything has read the folder.
fn after_the_listing(vitest: &str, file: &str, after: u32) {
    let name = format!("loads-{after}-{file}");
    let index = match file {
        "index.js" => RIGHT,
        _ => "export {default} from './inner.js';",
    };
    let (t, mut e, mut clock) = start(&name, vitest, index);
    write(&t.0.join("dep/inner.js"), RIGHT);
    clock.ends(&mut e, &Pass);
    let save = format!(r#"{{"file":"/dep/{file}","after":{after},"text":"{BROKEN}"}}"#);
    write(&t.0.join("save"), &save);
    write(&t.0.join("dep/other.js"), "a save");
    clock.pass();
    clock.ends(&mut e, &Fail);
    assert!(!t.0.join("save").exists());
    // And back, with nothing else that moves.
    write(&t.0.join("dep").join(file), RIGHT);
    clock.pass();
    clock.ends(&mut e, &Pass);
    e.shutdown().unwrap();
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_save_right_after_vitest_loaded_the_file_is_in_the_run() {
    for after in [36, 150] {
        after_the_listing("vitest", "index.js", after);
    }
    after_the_listing("vitest-4.1", "index.js", 36);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn so_is_one_of_a_file_that_only_the_package_loads() {
    for vitest in ["vitest", "vitest-4.1"] {
        after_the_listing(vitest, "inner.js", 36);
    }
}

/// The run itself loads `late.js`, and it is saved right before that. The run
/// has the new text and the key of the old one, so nothing of it is kept.
fn in_the_run(vitest: &str) {
    let (t, mut e, mut clock) = start("loads-late", vitest, RIGHT);
    write(&t.0.join("dep/late.js"), BROKEN);
    let spec = "import {expect,it} from 'vitest';import 'dep';const name='dep/late.js';\
        it('v',async()=>expect((await import(name)).default).toBe(1));";
    t.write("a.spec.mjs", spec);
    let save = format!(r#"{{"file":"/dep/late.js","before":true,"text":"{RIGHT}"}}"#);
    write(&t.0.join("save"), &save);
    let batch = result(&mut e, clock.now());
    assert!(!t.0.join("save").exists());
    let decisions: Vec<_> = batch.files.iter().map(|f| f.decision).collect();
    assert!(
        matches!(decisions[..], [Decision::Stale | Decision::Unstable]),
        "{decisions:?}"
    );
    clock.ends(&mut e, &Pass);
    write(&t.0.join("dep/late.js"), BROKEN);
    clock.pass();
    clock.ends(&mut e, &Fail);
    e.shutdown().unwrap();
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_save_between_the_check_and_the_load_refuses_the_run() {
    for vitest in ["vitest", "vitest-4.1"] {
        in_the_run(vitest);
    }
}

/// The package builds the module it loads, with the time in it, so Squeal
/// knows it as the runs' own. The run after a save uses what it built itself.
fn built_in_the_run(vitest: &str) {
    let index = "import fs from 'node:fs';const at=n=>new URL(n,import.meta.url);\
        fs.writeFileSync(at('./built.js'),fs.readFileSync(at('./source.js'))+'//'+process.hrtime.bigint());\
        export default (await import('./built.js')).default;";
    let (t, mut e, mut clock) = start("loads-built", vitest, index);
    write(&t.0.join("dep/source.js"), RIGHT);
    write(&t.0.join("dep/built.js"), RIGHT);
    // The rests between the runs, each a jump of the clock.
    for _ in 0..40 {
        for _ in 0..60 {
            pump(&mut e, clock.now());
            std::thread::sleep(Duration::from_millis(5));
        }
        if super::linked_modules::outcome(&e) == Some(Pass) {
            break;
        }
        clock.pass();
    }
    clock.ends(&mut e, &Pass);
    write(&t.0.join("dep/source.js"), BROKEN);
    clock.pass();
    clock.ends(&mut e, &Fail);
    e.shutdown().unwrap();
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_module_that_the_run_builds_first_is_not_an_old_one() {
    for vitest in ["vitest", "vitest-4.1"] {
        built_in_the_run(vitest);
    }
}
