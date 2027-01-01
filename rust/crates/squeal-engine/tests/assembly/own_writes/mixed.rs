//! Only the failures of such a run are told. What else it says rests on files
//! that somebody else can have changed meanwhile.
use super::*;
use squeal_engine::outcomes::{Check, FileOutcome, Kind, Transition};

/// The flag that `works` read before somebody else changed it.
const FLAG: &str = "if(fs.readFileSync('out/d/flag','utf8')!=='good')throw Error('signal');";

/// A failing `works` beside a passing `other`, saved. Then the file `next`, whose
/// run is open and has read the flag.
fn begin(name: &str, next: &str) -> (Scratch, WorktreeEngine) {
    let t = Scratch::new(name);
    let names = &["out/d/old", "out/d/flag"];
    let first = "fs.readFileSync('out/d/flag');throw Error('signal');},30000);it('other',()=>{";
    let mut e = start(&t, "out/\n", &[], names, first);
    while result(&mut e, 0).files[0].decision != Decision::Accepted {}
    t.write("out/d/flag", "good");
    fs::write(t.0.join("gate"), "").unwrap();
    t.write("a.test.mjs", next);
    e.reconcile();
    paused(&t, &mut e);
    (t, e)
}

fn outcome(file: &FileOutcome, name: &str) -> Outcome {
    let of = |s: &&squeal_engine::outcomes::State| match &s.check {
        Check::Test(n) => n.to_string_lossy() == name,
        _ => false,
    };
    file.states.iter().find(of).map(|s| s.outcome).unwrap()
}

/// `works` passes, is skipped or is gone, each time because of the old flag.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn no_recovery_is_told_beside_a_failure() {
    let other =
        format!("it('other',async()=>{{{SHOT}{BACK}await pause();throw Error('broken');}},30000);");
    let good = "fs.readFileSync('out/d/flag','utf8')==='good'";
    for works in [
        format!("it('works',()=>{{{FLAG}}});"),
        format!("it.skipIf({good})('works',()=>{{{FLAG}}});"),
        format!("if(!({good}))it('works',()=>{{{FLAG}}});"),
    ] {
        println!("{works}");
        let text = format!(
            "import {{it}} from 'vitest';import fs from 'node:fs';
const pause=async()=>{{fs.writeFileSync('../entered','');while(fs.existsSync('../gate'))await new Promise(r=>setTimeout(r,10))}};
{works}{other}"
        );
        let (t, mut e) = begin("mixed", &text);
        t.write("out/d/flag", "bad");
        fs::remove_file(t.0.join("gate")).unwrap();
        let mut batch = result(&mut e, 0);
        // The first run that reads a name can be refused. Nor then is it told.
        for n in 0.. {
            let file = &batch.files[0];
            let fixed = |t: &Transition| t.kind == Kind::FailToPass;
            assert!(!file.transitions.iter().any(fixed), "{file:?}");
            assert!(file.retired.is_empty(), "{file:?}");
            if file.decision == Decision::Seen {
                break;
            }
            assert!(n < 2, "{file:?}");
            batch = result(&mut e, 0);
        }
        let file = &batch.files[0];
        assert_eq!(outcome(file, "other"), Outcome::Fail);
        assert_ne!(outcome(file, "works"), Outcome::Pass);
        e.shutdown().unwrap();
    }
}

/// The same with nobody else: the pass is as good as any, but no key holds it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_pass_beside_a_told_failure_is_unknown() {
    let t = Scratch::new("beside");
    let body = format!("{SHOT}{BACK}throw Error('broken');}},30000);it('other',()=>{{");
    let mut e = start(&t, "out/\n", &[], &["out/d/old"], &body);
    for _ in 0..3 {
        let batch = result(&mut e, 0);
        let file = &batch.files[0];
        assert_eq!(file.decision, Decision::Seen);
        assert_eq!(outcome(file, "works"), Outcome::Fail);
        assert_eq!(outcome(file, "other"), Outcome::Unknown);
    }
    e.shutdown().unwrap();
}

/// A module that no key has yet is code too. Its failure can be of code that is
/// no longer there.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_new_module_that_another_process_changed_refuses_the_failure() {
    let load = "const{value}=await import(/* @vite-ignore */ process.cwd()+'/out/d/'+'gen.mjs');";
    let child = "const value=execFileSync(process.execPath,['-e',\"import('./out/d/gen.mjs').then(m=>process.stdout.write(m.value))\"],{encoding:'utf8'});";
    for (runner, load) in [
        ("vitest", load),
        ("node:test", load),
        ("vitest", child),
        ("node:test", child),
    ] {
        println!("{runner} {load}");
        let t = Scratch::new("module");
        let spec = |body: &str| {
            scratch::spec(&t, "a.test.mjs", body);
            if runner == "node:test" {
                let text = fs::read_to_string(t.0.join("repo/a.test.mjs")).unwrap();
                let text =
                    text.replace("import {it} from 'vitest'", "import {it} from 'node:test'");
                t.write("a.test.mjs", &text.replace(",30000)", ")"));
            }
        };
        scratch::project(&t, "out/\n", &[], &["out/d/old"], "");
        t.write("out/d/gen.mjs", "export const value='bad';");
        if runner == "node:test" {
            t.write("squeal.config.json", r#"{"nodeTest":[{"name":"app","include":["*.test.mjs"]}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
            t.write("vitest.config.mjs", "export default {test:{include:[]}};");
        }
        spec("");
        let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        while result(&mut e, 0).files[0].decision != Decision::Accepted {}
        fs::write(t.0.join("gate"), "").unwrap();
        spec(&format!(
            "{load}{SHOT}{BACK}await pause();if(value==='bad')throw Error('old');"
        ));
        e.reconcile();
        paused(&t, &mut e);
        t.write("out/d/gen.mjs", "export const value='good';");
        fs::remove_file(t.0.join("gate")).unwrap();
        let batch = result(&mut e, 0);
        println!("{:?}", batch.files[0].decision);
        assert!(!failed(&batch.files[0]), "{batch:?}");
        e.shutdown().unwrap();
    }
}
