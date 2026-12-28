//! 032-1073. An import misses a name, and a later one of the same run finds it.
//! It has gone when the run is judged, so nothing on the disk tells of it.
use super::missed_names::put;
use super::missed_there::{repo, there};
use super::scratch::git;
use super::*;
use squeal_engine::outcomes::FileOutcome;
use std::path::Path;

/// The name, and the topmost part of it that is missing: itself, or a folder.
const NAMES: [(&str, &str); 3] = [
    ("x.mjs", "x.mjs"),
    ("lib/x.mjs", "lib/x.mjs"),
    ("g/deep/x.mjs", "g"),
];

/// It passes only because somebody made the name between two of its imports.
fn found(t: &Scratch, name: &str) -> String {
    let dir = Path::new(name).parent().unwrap().display();
    format!(
        "const v=await load('/{name}');\
execFileSync('/bin/sh',['-c','/bin/mkdir -p ./{dir};echo \"export default 2;\" >{name}']);\
const w=await load('/{name}?again');fs.writeFileSync('{}/seen','');if(v!==0||w!==2)throw Error(v+' '+w);",
        t.0.display()
    )
}

/// The runner's own process removes it, right after its last look at the name:
/// it still was as the run had loaded it.
fn removes(t: &Scratch, name: &str, top: &str) {
    let dir = t.0.display();
    let config = format!(
        "import {{createRequire}} from 'node:module';\
const q=createRequire(import.meta.url),fs=q('node:fs'),{{statSync}}=fs;\
fs.statSync=(at,...rest)=>{{const was=statSync(at,...rest);\
if(String(at).endsWith('/{name}')&&fs.existsSync('{dir}/seen')){{\
fs.rmSync(String(at).slice(0,-'{name}'.length)+'{top}',{{recursive:true}});fs.renameSync('{dir}/seen','{dir}/gone')}}\
return was}};q('node:module').syncBuiltinESMExports();\
export default {{test:{{cache:false,include:['*.test.mjs']}}}};"
    );
    t.write("vitest.config.mjs", &config);
    git(t, &["add", "-A"]);
}

/// What the runs of `a` end in, up to its first pass.
fn runs(e: &mut WorktreeEngine, mut each: impl FnMut(&FileOutcome)) -> Vec<Decision> {
    let mut ends = vec![];
    until(|| {
        let files = pump(e, 0).into_iter().flat_map(|b| b.files);
        for file in files.filter(|f| f.file.path == "a.test.mjs") {
            each(&file);
            ends.push(file.decision);
        }
        ends.len() == 3 || ends.contains(&Decision::Accepted)
    });
    ends
}

fn here(t: &Scratch) -> WorktreeEngine {
    WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap()
}

fn leaves_no_pass(start: fn(&Scratch) -> WorktreeEngine) {
    let mut all = vec![];
    for (name, top) in NAMES {
        let t = Scratch::new("missed-found");
        repo(&t, "", &found(&t, name));
        removes(&t, name, top);
        let mut e = start(&t);
        let ends = runs(&mut e, |file| {
            assert!(!t.0.join("repo").join(name).exists());
            let gone = fs::remove_file(t.0.join("gone"));
            assert!(gone.is_ok(), "nobody removed {name}: {file:?}");
        });
        all.push((name, ends));
        e.shutdown().unwrap();
    }
    // Then its key says that the name is missing, as of any that a test makes.
    let want = [Decision::Unstable, Decision::Accepted];
    assert!(all.iter().all(|(_, ends)| *ends == want), "{all:?}");
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_missed_name_that_a_later_import_found_leaves_no_pass_here() {
    leaves_no_pass(here);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_missed_name_that_a_later_import_found_leaves_no_pass_there() {
    leaves_no_pass(there);
}

/// Nobody comes between. `first`: what the first run of each test ends in, if
/// its report says that it asked for the topmost missing name in another way.
fn keeps_the_pass(start: fn(&Scratch) -> WorktreeEngine, first: &[Decision]) {
    let new = "const d=fs.mkdtempSync('/tmp/squeal-1073-');\
fs.writeFileSync(d+'/m.mjs','export default 1');const w=await load(d+'/m.mjs');\
fs.rmSync(d,{recursive:true});if(w!==1||fs.existsSync('tmp'))throw Error(w);";
    let missing = "if(fs.existsSync('x.mjs')||await load('/x.mjs')!==0)throw Error('x');";
    let other = "if(await load('/lib/y')!==3)throw Error('y');";
    for (body, before, comes) in [
        (new, first, "tmp/f"),
        (missing, first, "x.mjs"),
        // It misses `lib/y.mjs`, which stays an input, and finds this one.
        (other, &[][..], "lib/y.mjs"),
    ] {
        let t = Scratch::new("missed-kept");
        repo(&t, "", body);
        t.write("lib/y.ts", "export default 3");
        git(&t, &["add", "-A"]);
        let mut e = start(&t);
        let all = runs(&mut e, |_| ());
        assert_eq!(all, [before, &[Decision::Accepted]].concat(), "{body}");
        put(&t, comes, "export default 4");
        e.reconcile();
        until(|| pump(&mut e, 0).is_some_and(|b| b.files.iter().any(failed)));
        e.shutdown().unwrap();
    }
}

fn failed(file: &FileOutcome) -> bool {
    file.states.iter().any(|s| s.outcome == Outcome::Fail)
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_that_was_asked_for_twice_and_never_came_keeps_the_pass_here() {
    keeps_the_pass(here, &[]);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_that_was_asked_for_twice_and_never_came_keeps_the_pass_there() {
    // Only a run here has the folders to say that nothing came. The second run
    // has the name in its key.
    keeps_the_pass(there, &[Decision::Unstable]);
}
