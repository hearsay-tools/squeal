//! 032-1262. A test that makes a folder on a remote machine under a name of its
//! own, new each time and not one that Squeal sees being made up. Nobody can say
//! what stood there, so no run of it is saved. The second one is told, and no
//! other follows until something changes or somebody asks.
use super::missed_names::put;
use super::missed_there::{FILES, held, repo, there};
use super::scratch::{git, spec};
use super::*;
use squeal_engine::assembly::FileStatus;

const IGNORE: &str = ".tmp/\n";

/// Notes each run outside the project. Asks for `none` below the folder `dir`
/// before it makes that folder. If it `looks`, it asks for `dir` too, and writes
/// and reads a file there, as Vitest does with its own temporary folder. If not,
/// it asks for nothing but `none`: `rmSync` would ask for `dir`.
fn makes(t: &Scratch, dir: &str, looks: bool) -> String {
    let (found, uses) = match looks {
        true => (
            "fs.existsSync(d)||",
            "fs.writeFileSync(d+'/f','1');fs.readFileSync(d+'/f');fs.rmSync(d,{recursive:true});",
        ),
        false => ("", "fs.rmdirSync(d);"),
    };
    format!(
        "fs.appendFileSync('{}/runs','x');const d={dir};if({found}fs.existsSync(d+'/none'))throw Error('found');\
fs.mkdirSync(d,{{recursive:true}});{uses}",
        t.0.display()
    )
}
const NEW: &str = "'fix/.tmp/s-'+Math.random()";
/// Not ignored by git: the runner itself leaves out ignored names below a
/// folder that the run made.
const SEEN_BY_GIT: &str = "'fix/s-'+Math.random()";

fn runs(t: &Scratch) -> usize {
    fs::read(t.0.join("runs")).map_or(0, |b| b.len())
}

fn begin(t: &Scratch, body: &str) -> WorktreeEngine {
    repo(t, IGNORE, body);
    there(t)
}

type Ran = (Decision, Vec<Outcome>);

/// The next run of the first file.
fn next(e: &mut WorktreeEngine, now: u64) -> Ran {
    loop {
        for file in result(e, now).files {
            if file.file.path == FILES[0] {
                if matches!(file.decision, Decision::Accepted | Decision::Seen) {
                    assert_eq!(file.remote.as_deref(), Some("fake"));
                }
                let states = file.states.iter().map(|s| s.outcome).collect();
                return (file.decision, states);
            }
        }
    }
}

/// Nothing runs at `now`.
fn quiet(e: &mut WorktreeEngine, now: u64) {
    for _ in 0..100 {
        let batch = pump(e, now);
        let files = batch.iter().flat_map(|b| &b.files);
        assert!(files.into_iter().all(|f| f.file.path != FILES[0]), "{now}");
        std::thread::sleep(Duration::from_millis(4));
    }
    assert!(!e.status().running);
}

fn first(e: &WorktreeEngine) -> FileStatus {
    let mut files = e.status().files.into_iter();
    files.find(|f| f.file.path == FILES[0]).unwrap()
}

fn rests(e: &WorktreeEngine) -> bool {
    let view = e.status_view();
    let mut files = view.files();
    files.any(|f| f.path == FILES[0] && f.rests)
}

fn refused(ran: Ran) {
    assert_eq!(ran.0, Decision::Unstable, "{ran:?}");
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_run_that_makes_new_names_each_time_is_told_once_and_not_repeated() {
    for fails in [false, true] {
        println!("fails {fails}");
        let t = Scratch::new("unsaved-there");
        let end = if fails { "throw Error('red')" } else { "" };
        let dir = if fails { SEEN_BY_GIT } else { NEW };
        let mut e = begin(&t, &format!("{}{end}", makes(&t, dir, !fails)));
        let told = [Outcome::Pass, Outcome::Fail][usize::from(fails)];
        let mut ran = 0;
        let mut now = 0;
        for edit in 0..2 {
            refused(next(&mut e, now));
            let (decision, states) = next(&mut e, now);
            assert_eq!(decision, Decision::Seen);
            assert!(states.contains(&told), "{states:?}");
            assert!(!states.contains(&Outcome::Unknown), "{states:?}");
            ran += 2;
            assert_eq!(runs(&t), ran);
            // The rests of a refused run: 30 s, then hours, up to a day.
            for later in [0, 31_000, 700_000, 4_000_000, 90_000_000] {
                now += later;
                quiet(&mut e, now);
            }
            assert_eq!(runs(&t), ran);
            let file = first(&e);
            assert!(!file.current && !rests(&e), "{file:?}");
            assert!(file.known.unwrap().key.is_none());
            // Somebody who asks gets one run.
            e.request(&[file.file], now + 60_000).unwrap();
            assert_eq!(next(&mut e, now).0, Decision::Seen);
            ran += 1;
            quiet(&mut e, now);
            assert_eq!(runs(&t), ran);
            let text = fs::read_to_string(t.0.join("repo").join(FILES[0])).unwrap();
            t.write(FILES[0], &format!("{text}//{edit}\n"));
            e.reconcile();
            now += 1_000;
        }
        e.shutdown().unwrap();
    }
}

/// The second run finds the names of the first among its inputs. But if it
/// also asked for a folder that it made, nobody knows which came first.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_run_that_makes_the_same_names_each_time_is_saved() {
    for (dir, looks, end) in [
        ("'fix/s'", false, Decision::Accepted),
        ("'fix/.tmp/s'", true, Decision::Seen),
    ] {
        println!("looks {looks}");
        let t = Scratch::new("unsaved-fixed");
        let mut e = begin(&t, &makes(&t, dir, looks));
        refused(next(&mut e, 0));
        assert_eq!(next(&mut e, 0).0, end);
        quiet(&mut e, 0);
        assert_eq!(first(&e).current, !looks);
        assert_eq!(runs(&t), 2);
        e.shutdown().unwrap();
    }
}

/// Another process makes the names, and this test looks at each one. A later run,
/// when the other one has ended, gives a result. So it rests and tries again.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_run_that_looks_at_new_names_of_others_tries_again() {
    let t = Scratch::new("unsaved-others");
    let out = t.0.display();
    let body = format!(
        "fs.appendFileSync('{out}/runs','x');\
const n=fs.existsSync('{out}/calm')?'calm':String(process.hrtime.bigint());\
if(fs.existsSync('fix/.tmp/'+n+'/v'))throw Error('found');"
    );
    let mut e = begin(&t, &body);
    for _ in 0..3 {
        refused(next(&mut e, 0));
    }
    quiet(&mut e, 0);
    assert!(rests(&e));
    fs::write(t.0.join("calm"), "").unwrap();
    // One run learns the name that stays, and the next one is saved.
    let mut last = Decision::Unstable;
    let mut now = 0;
    for _ in 0..2 {
        // Longer than each rest.
        now += 90_000_000;
        last = next(&mut e, now).0;
        if last == Decision::Accepted {
            break;
        }
        // Its rest begins with the first step after the run.
        quiet(&mut e, now);
    }
    assert_eq!(last, Decision::Accepted);
    e.shutdown().unwrap();
}

/// In its first two runs it makes a folder, and finds there what the other file
/// wrote meanwhile. If that one does not run beside it, it only passes.
const MEETS: &str = "fs.appendFileSync('OUT/ME-runs','x');\
const n=fs.readFileSync('OUT/ME-runs','utf8').length;\
const meet=at=>{fs.writeFileSync('OUT/ME'+at+n,'');try{execFileSync('sh',['-c',\
'for i in $(seq 300);do [ -e \"$1\" ]&&exit 0;sleep .01;done;exit 1','sh','OUT/PEER'+at+n]);\
return true}catch{return false}};\
const own='fix/ME-'+n,his='fix/PEER-'+n;\
if(n<3){fs.mkdirSync(own);if(meet('made')){fs.writeFileSync(his+'/ME','1');if(meet('put')){\
const found=fs.existsSync(own+'/PEER');meet('read');\
fs.unlinkSync(his+'/ME');if(found)throw Error('PEER was here')}}}";

/// Later each of the two passes. No run in which they met may be the last one.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn files_that_write_into_the_new_folders_of_each_other_run_again() {
    // It is not certain that the engine starts them together each time.
    assert!((0..8).any(|_| both_pass_after_they_met_twice()));
}

fn both_pass_after_they_met_twice() -> bool {
    let t = Scratch::new("unsaved-peers");
    repo(&t, IGNORE, "");
    put(&t, "fix/keep", "");
    let config = "export default {test:{cache:false,include:['*.test.mjs'],maxWorkers:2}};";
    t.write("vitest.config.mjs", config);
    let out = t.0.display().to_string();
    for (file, me, peer) in [(FILES[0], "A", "B"), (FILES[1], "B", "A")] {
        let body = MEETS.replace("PEER", peer).replace("ME", me);
        spec(&t, file, &body.replace("OUT", &out));
    }
    git(&t, &["add", "-A"]);
    let mut e = there(&t);
    let mut saved = 0;
    while saved < 2 {
        for file in result(&mut e, 0).files {
            println!("{} {:?}", file.file.path, file.decision);
            assert_ne!(file.decision, Decision::Seen, "{file:?}");
            if file.decision == Decision::Accepted {
                let mut states = file.states.iter();
                assert!(states.all(|s| s.outcome == Outcome::Pass), "{file:?}");
                saved += 1;
            }
        }
    }
    e.shutdown().unwrap();
    t.0.join("Aread2").exists() && t.0.join("Bread2").exists()
}

/// An input changes while the second run goes on: it is told to nobody.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_during_the_second_run_leaves_nothing_to_tell() {
    let t = Scratch::new("unsaved-edit");
    let second = format!(
        "if(fs.readFileSync('{}/runs','utf8')==='xx'){{{}}}",
        t.0.display(),
        held(&t, "", "")
    );
    let gate = t.0.join("gate");
    fs::write(&gate, "").unwrap();
    let mut e = begin(&t, &format!("{}{second}", makes(&t, NEW, true)));
    refused(next(&mut e, 0));
    until(|| {
        assert!(pump(&mut e, 0).is_none(), "it ended before the gate");
        t.0.join("entered").exists()
    });
    t.write(
        "lib/load.mjs",
        "export const load=()=>{throw Error('new')};load();",
    );
    fs::remove_file(gate).unwrap();
    let (decision, states) = next(&mut e, 0);
    assert_ne!(decision, Decision::Seen, "{states:?}");
    assert!(!states.contains(&Outcome::Pass), "{states:?}");
    until(|| {
        pump(&mut e, 0);
        let file = first(&e);
        let known = file.known.map(|k| k.states);
        known.is_some_and(|s| s.iter().any(|s| s.outcome == Outcome::Fail))
    });
    e.shutdown().unwrap();
}
