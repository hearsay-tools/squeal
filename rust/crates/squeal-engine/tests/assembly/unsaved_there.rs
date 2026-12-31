//! 032-1262. A test that makes a folder on a remote machine under a name of its
//! own, new each time and not one that Squeal sees being made up. Nobody can say
//! what stood there, so no run of it is saved. The second one is told, and no
//! other follows until something changes or somebody asks.
use super::missed_there::{FILES, held, repo, there};
use super::*;
use squeal_engine::assembly::FileStatus;

const IGNORE: &str = ".tmp/\n";

/// Notes each run outside the project, and looks for `none` below the folder `dir`.
fn makes(t: &Scratch, dir: &str) -> String {
    format!(
        "fs.appendFileSync('{}/runs','x');const d={dir};fs.mkdirSync(d,{{recursive:true}});\
if(fs.existsSync(d+'/none'))throw Error('found');fs.rmdirSync(d);",
        t.0.display()
    )
}
const NEW: &str = "'fix/.tmp/s-'+Math.random()";

fn runs(t: &Scratch) -> usize {
    fs::read(t.0.join("runs")).map_or(0, |b| b.len())
}

const BODY: &str = "/*body*/";

/// The first run of a file learns what it reads, and is saved. So `body` comes after it.
fn started(t: &Scratch, body: &str) -> WorktreeEngine {
    repo(t, IGNORE, BODY);
    let mut e = there(t);
    assert_eq!(next(&mut e, 0).0, Decision::Accepted);
    quiet(&mut e, 0);
    let text = fs::read_to_string(t.0.join("repo").join(FILES[0])).unwrap();
    t.write(FILES[0], &text.replace(BODY, body));
    e.reconcile();
    e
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
        let mut e = started(&t, &format!("{}{end}", makes(&t, NEW)));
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

/// The second run finds the names of the first among its inputs.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_run_that_makes_the_same_names_each_time_is_saved() {
    let t = Scratch::new("unsaved-fixed");
    let mut e = started(&t, &makes(&t, "'fix/.tmp/s'"));
    refused(next(&mut e, 0));
    assert_eq!(next(&mut e, 0).0, Decision::Accepted);
    quiet(&mut e, 0);
    assert!(first(&e).current);
    assert_eq!(runs(&t), 2);
    e.shutdown().unwrap();
}

/// Another process makes the names, and this test looks at each one. A later run,
/// when the other one has ended, gives a result. So it rests and tries again.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_run_that_looks_at_new_names_of_others_tries_again() {
    let t = Scratch::new("unsaved-others");
    let out = t.0.display();
    let body = format!(
        "fs.appendFileSync('{out}/runs','x');fs.mkdirSync('fix/.tmp',{{recursive:true}});\
const n=fs.existsSync('{out}/calm')?'calm':String(process.hrtime.bigint());\
if(fs.existsSync('fix/.tmp/'+n+'/v'))throw Error('found');"
    );
    let mut e = started(&t, &body);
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
        now += 4_000_000;
        last = next(&mut e, now).0;
        if last == Decision::Accepted {
            break;
        }
    }
    assert_eq!(last, Decision::Accepted);
    e.shutdown().unwrap();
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
    let mut e = started(&t, &format!("{}{second}", makes(&t, NEW)));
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

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn dbg_what_happens() {
    let fixed = "fs.mkdirSync('fix/.tmp',{recursive:true});";
    let asks = |n: &str| format!("fs.existsSync('fix/.tmp/s-'+{n}+'/v');");
    let hr = "process.hrtime.bigint()";
    for (what, body) in [
        ("makes", None),
        ("asks", Some(asks("Math.random()"))),
        ("asks hr", Some(format!("{fixed}{}", asks(hr)))),
        ("child", Some("execFileSync('node',['-e','const d=`fix/.tmp/s-`+Math.random();const f=require(`fs`);f.mkdirSync(d,{recursive:true});f.existsSync(d+`/none`);f.rmdirSync(d)']);".into())),
        ("lists", Some(format!("{fixed}const d=fs.mkdtempSync('fix/.tmp/x');fs.readdirSync('fix/.tmp');fs.rmdirSync(d);"))),
    ] {
        println!("##### {what}");
        let t = Scratch::new("dbg");
        let body = body.unwrap_or_else(|| makes(&t, NEW));
        repo(&t, IGNORE, &body);
        let mut e = there(&t);
        for step in 0..4 {
            println!("### step {step}");
            for n in 0..2 {
                let start = std::time::Instant::now();
                while start.elapsed() < Duration::from_millis(2500) {
                    for f in pump(&mut e, 0).into_iter().flat_map(|b| b.files) {
                        println!("RESULT {n} {} {:?}", f.file.path, f.decision);
                    }
                    std::thread::sleep(Duration::from_millis(2));
                }
            }
            let name = ["lib/load.mjs", "lib/load.mjs", FILES[0], ""][step];
            if !name.is_empty() {
                let text = fs::read_to_string(t.0.join("repo").join(name)).unwrap();
                t.write(name, &format!("{text}//{step}\n"));
                e.reconcile();
            }
        }
        e.shutdown().unwrap();
    }
}
