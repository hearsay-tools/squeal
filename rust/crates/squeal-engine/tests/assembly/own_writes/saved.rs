//! 032-1196. The test writes a module into a folder that Git ignores and then
//! imports it. Vite reads it for the test, so the runner host proves who wrote
//! it. Its result is saved, and what stands there says nothing to the next run.
use super::super::scratch::{gives_up, project, saves};
use super::*;

const LOAD: &str =
    "const p='/out/m.mjs';const{value}=await import(/* @vite-ignore */ process.cwd()+p);";

fn writes(value: &str) -> String {
    format!(
        "fs.mkdirSync('out',{{recursive:true}});fs.writeFileSync('out/m.mjs','export const value='+{value});"
    )
}

/// Nothing runs for some time, and the result stays.
fn rests(e: &mut WorktreeEngine) {
    e.reconcile();
    for _ in 0..100 {
        assert!(pump(e, 0).is_none(), "it runs again");
        std::thread::sleep(Duration::from_millis(4));
    }
    assert!(e.status().files[0].current);
}

/// The result of the next key, after at most one rerun.
fn next(e: &mut WorktreeEngine) -> Outcome {
    e.reconcile();
    for _ in 0..2 {
        let batch = result(e, 0);
        if batch.files[0].decision == Decision::Accepted {
            return batch.files[0].states[0].outcome;
        }
    }
    panic!("not saved: {:?}", e.status().files[0]);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn what_stands_there_says_nothing_to_it() {
    let body = |value| [&writes(value), LOAD, "if(value!==1)throw Error('value');"].concat();
    // Nothing, and what somebody else left there.
    for names in [&[][..], &["out/m.mjs"]] {
        let t = Scratch::new("own");
        let mut e = start(&t, "out/\n", &[], names, &body("1"));
        saves(&mut e);
        t.write("out/m.mjs", "export const value=7");
        rests(&mut e);
        fs::remove_file(t.0.join("repo/out/m.mjs")).unwrap();
        rests(&mut e);
        // Beside the wrong text, what the test does now decides.
        t.write("out/m.mjs", "export const value=1");
        spec(&t, "a.test.mjs", &body("2"));
        assert_eq!(next(&mut e), Outcome::Fail);
        t.write("out/m.mjs", "export const value=2");
        spec(&t, "a.test.mjs", &format!("{};", body("1")));
        assert_eq!(next(&mut e), Outcome::Pass);
        e.shutdown().unwrap();
    }
}

/// The text has the value of a file of the project, and that file is an input.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn what_it_made_the_module_of_is_an_input() {
    let t = Scratch::new("own-data");
    let write = writes("fs.readFileSync('data','utf8')");
    let body = [&write, LOAD, "if(value!==1)throw Error('value');"].concat();
    project(&t, "out/\n", &[], &[], &body);
    t.write("data", "1");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    saves(&mut e);
    for (data, says) in [("2", Outcome::Fail), ("1", Outcome::Pass)] {
        t.write("data", data);
        e.reconcile();
        // Each of the two was saved before or is run now.
        if !(e.status().files[0].current && says == Outcome::Pass) {
            assert_eq!(next(&mut e), says, "{data}");
        }
    }
    e.shutdown().unwrap();
}

/// On the other way the module is what somebody else left there.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_module_written_on_one_way_only_is_an_input_of_the_other() {
    let t = Scratch::new("own-ways");
    let body = [
        "if(fs.readFileSync('flag','utf8')==='write'){",
        &writes("1"),
        "}",
        LOAD,
        "if(value!==1)throw Error('value');",
    ]
    .concat();
    project(&t, "out/\n", &[], &["out/m.mjs"], &body);
    t.write("flag", "write");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    saves(&mut e);
    t.write("out/m.mjs", "export const value=2");
    rests(&mut e);
    t.write("flag", "leave");
    assert_eq!(next(&mut e), Outcome::Fail);
    for (text, says) in [("1;", Outcome::Pass), ("3", Outcome::Fail)] {
        t.write("out/m.mjs", &format!("export const value={text}"));
        assert_eq!(next(&mut e), says, "{text}");
    }
    e.shutdown().unwrap();
}

/// Not that of a file that Git tracks, nor one where somebody else wrote too.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn what_is_not_its_own_is_never_saved() {
    let new = writes("Date.now()");
    let child = "fs.mkdirSync('out',{recursive:true});execFileSync(process.execPath,\
['-e',\"require('fs').writeFileSync('out/m.mjs','export const value='+Date.now())\"]);";
    for (tracked, write) in [(&["out/m.mjs"][..], new.as_str()), (&[], child)] {
        println!("{write}");
        let t = Scratch::new("not-own");
        project(&t, "", tracked, &[], &[write, LOAD].concat());
        t.write(".gitignore", "node_modules/\nout/\n");
        let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        gives_up(&mut e, "");
        e.shutdown().unwrap();
    }
}

/// Two projects run the same file at the same time, and each writes the module.
/// Nobody can tell whose text either of them imported.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn two_projects_that_write_the_same_module_save_nothing_of_one_run() {
    for value in ["process.env.VALUE", "1"] {
        let t = Scratch::new("own-two");
        let wait = "await new Promise(r=>setTimeout(r,60));";
        project(
            &t,
            "out/\n",
            &[],
            &[],
            &[&writes(value), wait, LOAD].concat(),
        );
        t.write(
            "vitest.config.mjs",
            "export default {test:{cache:false,projects:['1','2'].map(name=>({test:{name,include:['*.test.mjs'],env:{VALUE:name}}}))}};",
        );
        let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        let mut both = 0;
        loop {
            let batch = result(&mut e, 0);
            let saved = batch.files.iter().any(|f| f.decision == Decision::Accepted);
            assert!(batch.files.len() == 1 || !saved, "{batch:?}");
            both += usize::from(batch.files.len() == 2);
            let files = e.status().files;
            if files
                .iter()
                .all(|f| f.current || f.phase == Some(Phase::Unknown))
            {
                break;
            }
            assert!(both < 9, "{files:?}");
        }
        assert!(both > 0);
        e.shutdown().unwrap();
    }
}
