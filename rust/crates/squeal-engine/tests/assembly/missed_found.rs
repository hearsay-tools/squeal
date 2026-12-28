//! 032-1073. An import misses a name, and a later one of the same run finds it.
//! It has gone when the run is judged, so nothing on the disk tells of it.
use super::missed_names::put;
use super::missed_there::{TMP, made, module, repo, runs, there, top};
use super::scratch::{git, spec};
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

/// It names no file: the test passes only because the folder lists the name. An
/// earlier run has put that folder in the key. The third name is in a `tmp` of the
/// project, and that run loads a module from another one too. The last import finds
/// its module outside, and the listing shows the topmost part of the missed name.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_missed_name_that_a_listing_showed_leaves_no_pass_there() {
    let own = format!("{TMP}/x.mjs");
    let all = "{recursive:true}";
    let mut ends = vec![];
    for (name, dir, how, loads) in [
        (Some("x.mjs"), ".", "{}", ""),
        (Some("lib/x.mjs"), "lib", "{}", ""),
        (Some(&*own), TMP, "{}", TEMPORARY),
        (None, ".", "{}", ""),
        (None, ".", all, ""),
    ] {
        let t = Scratch::new("missed-listed");
        let (name, shows, found) = match name {
            Some(name) => (name.to_owned(), "x.mjs".to_owned(), 0),
            None => (module(&t), top(&module(&t)).to_owned(), 1),
        };
        let (make, gone) = made(&name);
        let lists = format!("const names=()=>fs.readdirSync('{dir}',{how});names();");
        let test = format!("const {{load}}=await import('./lib/load.mjs');{lists}");
        repo(&t, "", &lists);
        put(&t, &format!("{TMP}/keep.mjs"), "export default 1;");
        git(&t, &["add", "-A"]);
        let mut e = there(&t);
        assert_eq!(runs(&mut e, |_| ()).last(), Some(&Decision::Accepted));
        let looks = format!("if(!names().includes('{shows}'))throw Error('l');");
        let misses = format!("if(await load('/{name}')!=={found})throw Error('v');");
        let body = format!("{test}{loads}{misses}{make}{looks}{gone}");
        spec(&t, "a.test.mjs", &body);
        e.reconcile();
        ends.push((shows, how, runs(&mut e, |_| ())));
        e.shutdown().unwrap();
    }
    let passed = |(_, _, first): &(_, _, Vec<_>)| first[0] == Decision::Accepted;
    assert!(!ends.iter().any(passed), "{ends:?}");
}

/// It loads a module from a new folder outside the project.
const TEMPORARY: &str = "const d=fs.mkdtempSync(fs.realpathSync('/tmp')+'/squeal-1073-');\
fs.writeFileSync(d+'/m.mjs','export default 1');const w=await load(d+'/m.mjs');\
fs.rmSync(d,{recursive:true});if(w!==1)throw Error(w);";

/// Nobody comes between. `first`: what each test ends in before its pass.
fn keeps_the_pass(start: fn(&Scratch) -> WorktreeEngine, first: [&[Decision]; 5]) {
    let asked = format!("{TEMPORARY}if(fs.existsSync('{TMP}'))throw Error('t');");
    let beside = format!(
        "{TEMPORARY}execFileSync('/bin/sh',['-c','echo >own;/bin/rm own']);fs.readFileSync('lib/y.ts');"
    );
    let missing = "if(fs.existsSync('x.mjs')||await load('/x.mjs')!==0)throw Error('x');";
    let other = "if(await load('/lib/y')!==3)throw Error('y');";
    let below = format!("{TMP}/f");
    for ((body, comes), before) in [
        // What #393 is about. Nothing makes it fail.
        (TEMPORARY, None),
        // Another name comes and goes, so no folder can say what was missing. The
        // file that it reads makes its key grow.
        (&beside, None),
        (&asked, Some(&*below)),
        (missing, Some("x.mjs")),
        // It misses `lib/y.mjs`, which stays an input, and finds this one.
        (other, Some("lib/y.mjs")),
    ]
    .into_iter()
    .zip(first)
    {
        let t = Scratch::new("missed-kept");
        repo(&t, "", body);
        t.write("lib/y.ts", "export default 3");
        git(&t, &["add", "-A"]);
        let mut e = start(&t);
        let all = runs(&mut e, |_| ());
        assert_eq!(all, [before, &[Decision::Accepted]].concat(), "{body}");
        if let Some(comes) = comes {
            put(&t, comes, "export default 4");
            e.reconcile();
            until(|| pump(&mut e, 0).is_some_and(|b| b.files.iter().any(failed)));
        }
        e.shutdown().unwrap();
    }
}

fn failed(file: &FileOutcome) -> bool {
    file.states.iter().any(|s| s.outcome == Outcome::Fail)
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_that_was_asked_for_twice_and_never_came_keeps_the_pass_here() {
    keeps_the_pass(here, [&[]; 5]);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_that_was_asked_for_twice_and_never_came_keeps_the_pass_there() {
    // Only a run here has the folders to say that nothing came. The second run
    // has the name in its key, or the file that the test read. The first two never
    // had a result before 032-1073, the others are as they were.
    let once = &[Decision::Unstable][..];
    let stale = &[Decision::Stale][..];
    keeps_the_pass(there, [&[], stale, once, once, stale]);
}
