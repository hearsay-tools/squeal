//! 032-1379. The walks of one turn share what they read of a module. A file that
//! Git ignores comes while one of them goes on, and a `require` of a module that
//! another has walked already leads to it. The key names what the file brings.
use super::busy::now;
use super::*;

const HUB: &str = "import {createRequire} from 'node:module';
const require=createRequire(import.meta.url);
export default ()=>require('./gen/made.cjs');";

/// The transforms of `held.mjs` and `tail.mjs` wait while `../hold-<name>` exists.
const CONFIG: &str = "import fs from 'node:fs';
export default {test:{cache:false,include:['*.test.mjs']},plugins:[{name:'holds',enforce:'pre',async transform(_,id){
const name=id.match(/\\/(held|tail)\\.mjs$/)?.[1];
if(!name||!fs.existsSync(`../hold-${name}`))return;
fs.writeFileSync(`../under-${name}`,'');
while(fs.existsSync(`../hold-${name}`))await new Promise(r=>setTimeout(r,5));}}]};";

fn scene(name: &str) -> Scratch {
    let t = Scratch::new(name);
    install(&t);
    t.write(
        "squeal.config.json",
        r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},"observe":{"runtimeInputs":false}}"#,
    );
    t.write("vitest.config.mjs", CONFIG);
    t
}

/// The walk stands at `name`, and has read what it could beside it. Then `change`, and it goes on.
fn meanwhile(t: &Scratch, e: &mut WorktreeEngine, name: &str, change: impl FnOnce()) {
    until(|| {
        pump(e, now());
        t.0.join(format!("under-{name}")).exists()
    });
    // The answers of a turn come together, so only time tells.
    std::thread::sleep(Duration::from_millis(300));
    change();
    fs::remove_file(t.0.join(format!("hold-{name}"))).unwrap();
}

fn outcomes(e: &WorktreeEngine) -> Vec<(String, Outcome)> {
    let files = e.status().files.into_iter().filter(|f| f.current);
    let of =
        |f: squeal_engine::assembly::FileStatus| Some((f.file.path, f.known?.states[0].outcome));
    let mut all: Vec<_> = files.filter_map(of).collect();
    all.sort_by(|a, b| a.0.cmp(&b.0));
    all
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_file_that_comes_while_a_second_test_is_walked_is_in_its_key() {
    let t = scene("came-meanwhile");
    t.write(".gitignore", "node_modules/\ngen/\n");
    t.write("hub.mjs", HUB);
    t.write("held.mjs", "export {default} from './hub.mjs';");
    t.write("deep.cjs", "module.exports=1;");
    fs::create_dir(t.0.join("repo/gen")).unwrap();
    t.write(
        "a.test.mjs",
        "import {it,expect} from 'vitest';import made from './hub.mjs';it('a',()=>expect(typeof made).toBe('function'));",
    );
    t.write(
        "b.test.mjs",
        "import {it,expect} from 'vitest';import made from './held.mjs';it('b',()=>expect(made()).toBe(1));",
    );
    fs::write(t.0.join("hold-held"), "").unwrap();
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    // `a` has been walked.
    meanwhile(&t, &mut e, "held", || {
        t.write("gen/made.cjs", "module.exports=require('../deep.cjs');");
    });
    until(|| {
        pump(&mut e, now());
        outcomes(&e).len() == 2
    });
    let of = |a, b| vec![("a.test.mjs".to_owned(), a), ("b.test.mjs".to_owned(), b)];
    assert_eq!(outcomes(&e), of(Outcome::Pass, Outcome::Pass));
    let before = e.status().revision;
    t.write("deep.cjs", "module.exports=0;");
    until(|| {
        pump(&mut e, now());
        e.status().revision > before && e.control().ready && outcomes(&e).len() == 2
    });
    assert_eq!(
        outcomes(&e),
        of(Outcome::Pass, Outcome::Fail),
        "the old pass stands"
    );
    e.shutdown().unwrap();
}

/// 032-1410. A walk finds `a.txt`. That goes, a module made meanwhile reads the file of that
/// name in the public folder, and `a.txt` is back before the walk ends. A walk that kept its
/// first answer named only `a.txt`, and the pass stood after an edit of what the test read.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_file_that_is_back_before_the_walk_ends_does_not_hide_what_was_read() {
    let t = scene("back-meanwhile");
    t.write(".gitignore", "node_modules/\na.txt\n");
    fs::create_dir(t.0.join("repo/public")).unwrap();
    t.write("public/a.txt", "old");
    t.write("a.txt", "root");
    t.write("early.mjs", &HUB.replace("./gen/made.cjs", "./a.txt"));
    t.write(
        "held.mjs",
        "export {default} from '/a.txt?raw';import './tail.mjs';",
    );
    t.write("tail.mjs", "export const tail=1;");
    t.write(
        "a.test.mjs",
        "import './early.mjs';import read from './held.mjs';import {it,expect} from 'vitest';it('a',()=>expect(read).toBe('old'));",
    );
    for name in ["held", "tail"] {
        fs::write(t.0.join(format!("hold-{name}")), "").unwrap();
    }
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let (file, aside) = (t.0.join("repo/a.txt"), t.0.join("aside"));
    meanwhile(&t, &mut e, "held", || fs::rename(&file, &aside).unwrap());
    meanwhile(&t, &mut e, "tail", || fs::rename(&aside, &file).unwrap());
    let of = |outcome| vec![("a.test.mjs".to_owned(), outcome)];
    until(|| {
        pump(&mut e, now());
        e.control().ready && outcomes(&e) == of(Outcome::Pass)
    });
    let before = e.status().revision;
    t.write("public/a.txt", "new");
    until(|| {
        pump(&mut e, now());
        e.status().revision > before && e.control().ready && outcomes(&e) == of(Outcome::Fail)
    });
    e.shutdown().unwrap();
}
