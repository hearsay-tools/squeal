//! 032-1379. The walks of one turn share what they read of a module. A file that
//! Git ignores comes while one of them goes on, and a `require` of a module that
//! another has walked already leads to it. The key names what the file brings.
use super::busy::now;
use super::*;

const HUB: &str = "import {createRequire} from 'node:module';
const require=createRequire(import.meta.url);
export default ()=>require('./gen/made.cjs');";

/// The transform of `held.mjs` waits while `../hold` exists.
const CONFIG: &str = "import fs from 'node:fs';
export default {test:{cache:false,include:['*.test.mjs']},plugins:[{name:'holds',async transform(_,id){
if(!id.endsWith('/held.mjs')||!fs.existsSync('../hold'))return;
fs.writeFileSync('../under','');
while(fs.existsSync('../hold'))await new Promise(r=>setTimeout(r,5));}}]};";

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
    let t = Scratch::new("came-meanwhile");
    install(&t);
    t.write(".gitignore", "node_modules/\ngen/\n");
    t.write(
        "squeal.config.json",
        r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},"observe":{"runtimeInputs":false}}"#,
    );
    t.write("vitest.config.mjs", CONFIG);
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
    fs::write(t.0.join("hold"), "").unwrap();
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    until(|| {
        pump(&mut e, now());
        t.0.join("under").exists()
    });
    // `a` has been walked: the answers of a turn come together, so only time tells.
    std::thread::sleep(Duration::from_millis(300));
    t.write("gen/made.cjs", "module.exports=require('../deep.cjs');");
    fs::remove_file(t.0.join("hold")).unwrap();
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
