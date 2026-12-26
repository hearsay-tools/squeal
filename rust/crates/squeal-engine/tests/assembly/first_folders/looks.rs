//! 032-1013. The names in a folder change all the time, since each test makes
//! its project there. The watch tells each name that comes there. So a run that
//! looked for another one saw what its key says, whoever did the looking. A name
//! that came, also for a moment, is asked for again.
use super::*;

const NAME: &str = "box/cfg.json";
/// Each way to look at `P`, as the configuration search of Vite does.
const LOOKS: [&str; 8] = [
    "fs.existsSync(P)",
    "fs.statSync(P,{throwIfNoEntry:false})!==undefined",
    "(()=>{try{fs.statSync(P);return true}catch{return false}})()",
    "(()=>{try{fs.readFileSync(P);return true}catch{return false}})()",
    "await fs.promises.access(P).then(()=>true,()=>false)",
    "await fs.promises.readFile(P,'utf8').then(()=>true,()=>false)",
    "await new Promise(r=>fs.stat(P,(e)=>r(!e)))",
    "await new Promise(r=>fs.exists(P,r))",
];

/// Readers that no report of the run names, or not what they found.
const HIDDEN: [&str; 5] = [
    "(()=>{try{fs.realpathSync.native(P);return true}catch{return false}})()",
    "(()=>{try{fs.watch(P).close();return true}catch{return false}})()",
    // Node, killed before it could report.
    "cp.spawnSync(process.execPath,['-e',\"const fs=require('fs');\
     fs.writeSync(1,String(fs.existsSync('box/cfg.json')));process.kill(process.pid,9)\"])\
     .stdout.toString()==='true'",
    "cp.execFileSync('/usr/bin/git',['ls-files','-oi','--exclude-standard','box'])\
     .toString().includes('cfg.json')",
    "cp.spawnSync('/bin/sh',['-c','test -e box/cfg.json']).status===0",
];
/// The test itself has found it missing before.
fn hidden(look: &str) -> String {
    let look = look.replace("cp.", "process.getBuiltinModule('node:child_process').");
    format!("(globalThis.n=(globalThis.n??0)+1)===1?fs.existsSync(P):{look}")
}

/// Looks at the name in each of these ways, once before it says that it runs
/// and once when it may go on.
fn looker(looks: &[&str]) -> String {
    let looks = looks.join(",").replace("(P", &format!("('{NAME}'"));
    let looks = format!("[{looks}].join()");
    let test = lister("parts").replace(
        "let v;try{v=fs.readdirSync('parts',{recursive:false}).sort().join()}catch(e){v=e.code}",
        &format!("const v={looks};"),
    );
    test.replace(
        "fs.writeFileSync('../at','');",
        &format!("{looks};fs.writeFileSync('../at','');"),
    )
}
fn knows(known: bool) -> Seed {
    let observed = object! {"observed"=>array![object!{
        "testFile"=>object!{"project"=>"","path"=>"b.test.mjs"},
        "paths"=>array![NAME],"directories"=>array![]
    }]};
    Seed {
        observed: known.then_some(observed),
        ..Seed::default()
    }
}
fn ground(repo: &Path) {
    other(repo);
    fs::write(repo.join(".gitignore"), "node_modules/\nbox/\n").unwrap();
    fs::create_dir(repo.join("box")).unwrap();
    fs::write(repo.join("box/keep"), "").unwrap();
}
/// What another test does in the folder meanwhile.
fn busy(b: &Bed) {
    fs::create_dir(b.repo().join("box/other")).unwrap();
    b.t.write("box/other/f", "");
    fs::remove_dir_all(b.repo().join("box/other")).unwrap();
}
fn bed(name: &str, looks: &[&str], known: bool) -> Bed {
    Bed::knowing(name, &looker(looks), knows(known), ground)
}
fn off(looks: &[&str]) -> String {
    vec!["false"; looks.len()].join(",")
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_that_never_came_runs_no_test_again() {
    // Git does not call an empty folder ignored, until something is in it.
    fn empty(repo: &Path) {
        ground(repo);
        fs::remove_file(repo.join("box/keep")).unwrap();
    }
    for (n, kind) in (0..8).map(|n| (n, [n & 1, n & 2, n & 4].map(|bit| bit != 0))) {
        let [known, watched, bare] = kind;
        let ground = if bare { empty } else { ground };
        let mut b = Bed::knowing(&format!("looks{n}"), &looker(&LOOKS), knows(known), ground);
        busy(&b);
        b.look(watched);
        b.lists();
        busy(&b);
        b.look(watched);
        b.ends();
        assert_eq!(b.decisions(), [Decision::Accepted], "{kind:?}");
        // It comes: the test runs again.
        b.t.write(NAME, "");
        b.e.reconcile();
        b.until(|b| b.decisions().len() == 2);
        let all = off(&LOOKS);
        assert_eq!(b.seen(), [all.clone(), all.replace("false", "true")]);
        b.e.shutdown().unwrap();
    }
}

/// More names come than the system keeps for us. Then nobody knows of one more.
#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_that_came_when_events_were_lost_is_asked_for_again() {
    let most = fs::read_to_string("/proc/sys/fs/inotify/max_queued_events").unwrap();
    let most: usize = most.trim().parse().unwrap();
    let mut b = bed("looks-lost", &[&hidden(HIDDEN[4])], false);
    for n in 0..most + 1000 {
        let file = b.repo().join(["box/one", "box/two"][n % 2]);
        fs::write(&file, "").unwrap();
        fs::remove_file(file).unwrap();
    }
    b.t.write(NAME, "");
    b.lists();
    fs::remove_file(b.repo().join(NAME)).unwrap();
    b.ends();
    assert_eq!(b.seen(), ["true", "false"]);
    assert!(b.decisions().len() > 1);
    b.e.shutdown().unwrap();
}

/// Two test files of one run, each with a folder of its own in the shared one.
#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn two_tests_at_once_that_make_their_projects_in_one_folder_run_once() {
    let test = |me: &str, you: &str| {
        format!(
            "import {{it}} from 'vitest';import fs from 'node:fs';
it('t',{{timeout:30000}},async()=>{{const own=fs.mkdtempSync('box/{me}-');fs.writeFileSync(own+'/f','');
fs.writeFileSync('../in-{me}','');for(let n=0;n<2000&&!fs.existsSync('../in-{you}');n++)await new Promise(r=>setTimeout(r,5));
const found=await fs.promises.access('{NAME}').then(()=>true,()=>false);
fs.rmSync(own,{{recursive:true}});fs.rmSync('../in-{you}',{{force:true}});if(found||fs.existsSync('{NAME}'))throw Error('found')}});"
        )
    };
    let t = Scratch::new("two-at-once");
    super::project(&t);
    ground(&t.0.join("repo"));
    t.write(TEST, &test("a", "b"));
    t.write("b.test.mjs", &test("b", "a"));
    t.write(
        "vitest.config.mjs",
        "export default {test:{cache:false,include:['*.test.mjs'],minWorkers:2,maxWorkers:2}};",
    );
    commit(&t.0.join("repo"));
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let mut runs = vec![];
    until(|| {
        let files = pump(&mut e, now()).into_iter().flat_map(|b| b.files);
        runs.extend(files.map(|f| (f.file.path, f.decision)));
        let files = e.status().files;
        files.len() == 2 && files.iter().all(|f| f.current)
    });
    runs.sort_by(|a, b| a.0.cmp(&b.0));
    let once = |path: &str| (path.to_owned(), Decision::Accepted);
    assert_eq!(runs, [once(TEST), once("b.test.mjs")]);
    e.shutdown().unwrap();
}

/// The first run is never saved if one of its looks found the name.
fn found(known: bool) {
    let put = |b: &Bed| b.t.write(NAME, "");
    let drop = |b: &Bed| fs::remove_file(b.repo().join(NAME)).unwrap();
    let looks = LOOKS.map(str::to_owned).into_iter();
    for (n, look) in looks.chain(HIDDEN.map(hidden)).enumerate() {
        // Only this look finds it, and nobody hears of it. Then it is gone.
        let mut b = bed(&format!("found{known}{n}"), &[&look], known);
        put(&b);
        b.lists();
        drop(&b);
        b.ends();
        assert_eq!(b.seen(), ["true", "false"], "{look}");
        assert!(b.decisions().len() > 1, "{look}");
        b.e.shutdown().unwrap();
    }
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_new_name_that_any_reader_found_is_asked_for_again() {
    found(false);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_known_name_that_any_reader_found_is_asked_for_again() {
    found(true);
}

/// It comes when the test has looked, and stays or goes again. A folder with it
/// takes the place of the other one for a while.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_pass_never_outlives_a_name_that_came() {
    let looks = &LOOKS[4..5];
    for known in [false, true] {
        for watched in [false, true] {
            let start = |what: &str| bed(&format!("{what}{known}{watched}"), looks, known);
            let mut b = start("stays");
            b.lists();
            b.t.write(NAME, "");
            b.look(watched);
            b.ends();
            assert_eq!(b.seen(), ["false", "true"]);
            b.e.shutdown().unwrap();

            // Nobody can say that no reader saw it.
            let mut b = start("goes");
            b.lists();
            b.t.write(NAME, "");
            b.look(watched);
            fs::remove_file(b.repo().join(NAME)).unwrap();
            b.look(watched);
            b.ends();
            assert_eq!(b.seen().last().unwrap(), "false");
            assert!(b.decisions().len() > 1);
            b.e.shutdown().unwrap();

            let mut b = start("moved");
            let (here, away, new) = (b.repo().join("box"), b.t.0.join("away"), b.t.0.join("new"));
            fs::create_dir(&new).unwrap();
            fs::write(new.join("cfg.json"), "").unwrap();
            fs::rename(&here, &away).unwrap();
            fs::rename(&new, &here).unwrap();
            b.look(watched);
            b.lists();
            fs::rename(&here, &new).unwrap();
            fs::rename(&away, &here).unwrap();
            b.look(watched);
            b.ends();
            assert_eq!(b.seen(), ["true", "false"]);
            assert!(b.decisions().len() > 1);
            b.e.shutdown().unwrap();
        }
    }
}

/// The pass goes by its key to a worktree beside this one. There the name can be.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_pass_does_not_go_to_a_worktree_that_has_the_name() {
    let mut b = bed("looks-here", &LOOKS, false);
    busy(&b);
    b.lists();
    fs::remove_file(b.t.0.join("stay")).unwrap();
    let mut taught = None;
    b.until(|b| {
        taught = b.e.learned().cloned().or(taught.take());
        b.decisions().last() == Some(&Decision::Accepted)
    });
    let key = b.file().key;
    let seed = Seed {
        observed: Some(taught.expect("nothing learned")),
        ..Seed::default()
    };
    b.e.shutdown().unwrap();
    for there in [false, true] {
        let with = |repo: &Path| {
            ground(repo);
            fs::write(repo.join(NAME), "").unwrap();
        };
        let prepare = if there { with } else { ground };
        let mut b = Bed::knowing(
            &format!("looks-beside{there}"),
            &looker(&LOOKS),
            seed.clone(),
            prepare,
        );
        assert_eq!(b.file().key == key, !there);
        b.lists();
        b.ends();
        b.e.shutdown().unwrap();
    }
}
