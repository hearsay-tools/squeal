//! 032-1394. Somebody edits a source, a build writes for a while in a folder that
//! `a` lists too, and then somebody asks. Each line `TABLE` is one answer, to lay
//! beside those of another version.
use super::{Repo, repo};
use std::{
    fs,
    path::Path,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const ASKS: &[&[&str]] = &[
    &["status", "a.test.mjs", "--wait", "20000"],
    &["status", "src.mjs", "--wait", "20000"],
    &["run", "--all", "--wait", "20000"],
    &["run", "tests", "a.test.mjs", "--wait", "20000"],
    // Nobody asks. Its time is that until the store has the result.
    &[],
];

#[derive(Clone, Copy)]
struct Scene {
    name: &'static str,
    /// How many tests list the folder, and import the source.
    readers: usize,
    /// Each of them takes so long.
    takes: u32,
    /// For how long each build writes, one name each 110 ms.
    writes: u64,
    /// From the end of one to the next.
    pause: u64,
    /// The request comes so long after the build begins, and not at its end.
    asks_at: Option<u64>,
    /// Somebody edits the source before each build.
    edits: bool,
    times: u32,
    /// The answer is there by then.
    within: u64,
}
const BUILD: Scene = Scene {
    name: "4 s, 8 s pause",
    readers: 1,
    takes: 0,
    writes: 4_000,
    pause: 8_000,
    asks_at: None,
    edits: true,
    times: 4,
    within: 2_500,
};

fn clone(scene: &Scene) -> Repo {
    let takes = scene.takes;
    let list = format!(
        "if(!src)throw 1;Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,{takes});\
         fs.readdirSync('dist',{{recursive:true}})"
    );
    let r = repo("", &list);
    r.put(".gitignore", "node_modules/\ndist/\n");
    r.put("src.mjs", "export default 1;");
    fs::create_dir(r.root.join("dist")).unwrap();
    let text = fs::read_to_string(r.root.join("a.test.mjs")).unwrap();
    let text = format!("import src from './src.mjs';{text}");
    r.put("a.test.mjs", &text);
    for n in 1..scene.readers {
        r.put(&format!("a{n}.test.mjs"), &text);
    }
    r.cli(&["start"], 0);
    r.cli(&["run", "--all", "--wait", "30000"], 0);
    r
}

const PACE: u64 = 110;
/// Each build empties the folder first, and writes other names than the last one.
fn build(dist: &Path, n: u32, writes: Duration) {
    for old in fs::read_dir(dist).unwrap() {
        fs::remove_file(old.unwrap().path()).unwrap();
    }
    let began = Instant::now();
    for k in 0.. {
        if began.elapsed() >= writes {
            break;
        }
        fs::write(dist.join(format!("{n}-{k}.js")), "").unwrap();
        thread::sleep(Duration::from_millis(PACE));
    }
}

/// How many of the tests that list the folder have a result of a later run.
fn passed(r: &Repo, since: SystemTime) -> i64 {
    let since = since.duration_since(UNIX_EPOCH).unwrap().as_millis();
    let sql = "SELECT count(DISTINCT c.test_path) FROM results s
        JOIN checks c ON c.id=s.check_id JOIN runs r ON r.id=s.run_id
        WHERE c.test_path LIKE 'a%' AND s.outcome='pass' AND r.started_at>=?";
    let count = r.db().query_row(sql, [since as i64], |row| row.get(0));
    count.unwrap()
}

/// The exit code and the time of each answer, or that time after the build.
fn answers(scene: Scene, args: &[&str]) -> Vec<(Option<i32>, Duration)> {
    let r = clone(&scene);
    let mut all = vec![];
    let ms = Duration::from_millis;
    for n in 0..scene.times {
        if scene.edits {
            r.put("src.mjs", &format!("export default {};", n + 2));
        }
        let dist = r.root.join("dist");
        let writes = ms(scene.writes);
        let writer = thread::spawn(move || {
            build(&dist, n, writes);
            Instant::now()
        });
        let ended = |writer: thread::JoinHandle<Instant>| writer.join().unwrap();
        let (code, from, end) = if args.is_empty() {
            // The writer pauses after its last name, and a run can begin in that time.
            let (end, since) = (ended(writer), SystemTime::now() - ms(PACE));
            while passed(&r, since) < scene.readers as i64 && end.elapsed() < ms(scene.pause) {
                thread::sleep(ms(25));
            }
            let code = (end.elapsed() < ms(scene.pause)).then_some(0);
            if code.is_none() {
                let out = (r.cmd(env!("CARGO_BIN_EXE_squeal")).args(["status"])).output();
                println!("{}", String::from_utf8_lossy(&out.unwrap().stdout));
            }
            (code, end, Instant::now())
        } else {
            let mut writer = Some(writer);
            let mut from = Instant::now();
            match scene.asks_at {
                Some(at) => thread::sleep(ms(at)),
                None => from = ended(writer.take().unwrap()),
            }
            let out = r.cmd(env!("CARGO_BIN_EXE_squeal")).args(args).output();
            let (out, end) = (out.unwrap(), Instant::now());
            if let Some(writer) = writer {
                from = ended(writer).min(end);
            }
            if out.status.code() != Some(0) {
                let (said, why) = (&out.stdout, &out.stderr);
                println!("{}", String::from_utf8_lossy(said));
                println!("{}", String::from_utf8_lossy(why));
            }
            (out.status.code(), from, end)
        };
        let took = end - from;
        let what = args.get(..2).map_or("no request".into(), |a| a.join(" "));
        let (name, took_ms) = (scene.name, took.as_millis());
        println!("TABLE {name} | {what} | {n} | {code:?} | {took_ms} ms");
        all.push((code, took));
        thread::sleep((from + ms(scene.pause)).saturating_duration_since(Instant::now()));
    }
    r.stop();
    all
}

/// As soon after the last write as if nothing of this were there. That took half a
/// second, and with more or slower tests up to five here. A slow computer needs more.
fn is_answered(scene: Scene) {
    thread::scope(|s| {
        // Who neither edits nor asks waits until the worktree has been quiet for 20 s.
        for args in ASKS.iter().filter(|a| scene.edits || !a.is_empty()) {
            s.spawn(move || {
                for (code, took) in answers(scene, args) {
                    assert_eq!(code, Some(0), "{args:?}");
                    assert!(
                        took < Duration::from_millis(scene.within),
                        "{args:?}: {took:?}"
                    );
                }
            });
        }
    });
}

#[test]
#[ignore = "requires pnpm install"]
fn who_asks_after_a_build_has_the_verdict_as_soon_as_ever() {
    is_answered(BUILD);
}
#[test]
#[ignore = "requires pnpm install"]
fn who_asks_during_a_build_has_the_verdict_after_it() {
    is_answered(Scene {
        name: "4 s, asked after 2 s",
        asks_at: Some(2_000),
        pause: 5_000,
        ..BUILD
    });
}
#[test]
#[ignore = "requires pnpm install"]
fn twelve_tests_that_list_it_have_their_verdicts() {
    is_answered(Scene {
        name: "4 s, 12 tests",
        readers: 12,
        within: 10_000,
        ..BUILD
    });
}
#[test]
#[ignore = "requires pnpm install"]
fn a_second_build_right_after_the_first_changes_nothing() {
    is_answered(Scene {
        name: "4 s, 2 s pause",
        pause: 2_000,
        times: 8,
        ..BUILD
    });
}
#[test]
#[ignore = "requires pnpm install"]
fn without_an_edit_slow_tests_have_their_verdicts_too() {
    is_answered(Scene {
        name: "5 s, 4 slow tests, no edit",
        readers: 4,
        takes: 1_000,
        writes: 5_000,
        edits: false,
        within: 7_000,
        ..BUILD
    });
}
/// The folder is hidden in these.
#[test]
#[ignore = "requires pnpm install"]
fn who_asks_after_a_long_build_has_the_verdict_as_soon_as_ever() {
    is_answered(Scene {
        name: "15 s, 8 s pause",
        writes: 15_000,
        times: 3,
        ..BUILD
    });
}
#[test]
#[ignore = "requires pnpm install"]
fn who_asks_during_a_long_build_has_the_verdict_after_it() {
    is_answered(Scene {
        name: "15 s, asked after 12 s",
        writes: 15_000,
        asks_at: Some(12_000),
        times: 3,
        ..BUILD
    });
}

/// Nothing ends the writing, and the request has no limit of its own.
#[test]
#[ignore = "requires pnpm install"]
fn who_asks_without_a_limit_hears_which_folder_it_is() {
    thread::scope(|s| {
        for args in [&["run", "--all", "--wait"][..], &["run", "tests", "--wait"]] {
            s.spawn(move || {
                let r = clone(&BUILD);
                let dist = r.root.join("dist");
                let writer = thread::spawn(move || build(&dist, 0, Duration::from_secs(50)));
                // By then `a` has no result any more.
                thread::sleep(Duration::from_secs(4));
                let began = Instant::now();
                let out = (r.cmd(env!("CARGO_BIN_EXE_squeal")).args(args))
                    .output()
                    .unwrap();
                let (took, text) = (began.elapsed(), String::from_utf8_lossy(&out.stdout));
                let code = out.status.code();
                println!(
                    "TABLE no limit | {args:?} | 0 | {code:?} | {} ms",
                    took.as_millis()
                );
                println!("{text}");
                assert_eq!(code, Some(3), "{text}");
                assert!((30..40).contains(&took.as_secs()), "{took:?}");
                assert!(text.contains("writes in dist all the time"), "{text}");
                r.stop();
                writer.join().unwrap();
            });
        }
    });
}

/// A name that comes and goes, such as that of a lock: the folder is often as it was
/// in an earlier run, and who asks has the result of that one meanwhile. So nobody is
/// held up without end, and the folder may not be hidden after 10 s.
#[test]
#[ignore = "requires pnpm install"]
fn who_asks_beside_a_name_that_comes_and_goes_is_answered() {
    let r = clone(&BUILD);
    let (lock, began) = (r.root.join("dist/lock"), Instant::now());
    let writer = thread::spawn(move || {
        while began.elapsed().as_secs() < 40 {
            if fs::remove_file(&lock).is_err() {
                fs::write(&lock, "").unwrap();
            }
            thread::sleep(Duration::from_millis(110));
        }
    });
    let (mut asked, mut answered, mut n) = (0, 0, 0);
    while began.elapsed().as_secs() < 35 {
        let since = Instant::now();
        let args = ["status", "a.test.mjs", "--wait", "5000"];
        let out = r.cmd(env!("CARGO_BIN_EXE_squeal")).args(args).output();
        let (code, took) = (out.unwrap().status.code(), since.elapsed().as_millis());
        println!("TABLE a name comes and goes | status | {n} | {code:?} | {took} ms");
        // From then on nobody had an answer.
        if since - began > Duration::from_secs(15) {
            (asked, answered) = (asked + 1, answered + u32::from(code == Some(0)));
        }
        n += 1;
        thread::sleep(Duration::from_millis(700));
    }
    writer.join().unwrap();
    r.stop();
    assert!(2 * answered > asked, "{answered} of {asked}");
}
