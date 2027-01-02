//! 032-1394. A request that begins while the folder of `a` is hidden. Somebody
//! edits another test all the time, so what runs in the background waits. A line
//! `TABLE` is one answer, to lay beside those of another version.
use super::{Repo, repo};
use std::{
    fs,
    path::Path,
    sync::atomic::{AtomicBool, Ordering::Relaxed},
    thread,
    time::{Duration, Instant},
};

const ASKS: &[&[&str]] = &[
    &["status", "a.test.mjs"],
    &["status", "src.mjs"],
    &["run", "--all"],
    &["run", "tests", "a.test.mjs"],
];
const MS: fn(u64) -> Duration = Duration::from_millis;

/// How the writing ends, a second after the request begins.
#[derive(Clone, Copy, Debug)]
enum End {
    Still,
    /// Away, and back after a second.
    Renamed,
    /// Another folder with the same names.
    Copied,
    /// That began with an edit of `.gitignore`.
    Ignored,
}

/// Other names each time, or `a` would have a result of this folder.
fn write(r: &Repo, n: usize, time: Duration) {
    let began = Instant::now();
    for k in (0..).take_while(|_| began.elapsed() < time) {
        fs::write(r.root.join(format!("dist/{n}-{k}.js")), "").unwrap();
        thread::sleep(MS(110));
    }
}
fn end(root: &Path, how: End) {
    let (dist, old) = (root.join("dist"), root.join("old"));
    match how {
        End::Still | End::Ignored => (),
        End::Renamed => {
            fs::rename(&dist, &old).unwrap();
            thread::sleep(MS(1_000));
            fs::rename(&old, &dist).unwrap();
        }
        End::Copied => {
            fs::rename(&dist, &old).unwrap();
            fs::create_dir(&dist).unwrap();
            for name in fs::read_dir(&old).unwrap() {
                fs::write(dist.join(name.unwrap().file_name()), "").unwrap();
            }
        }
    }
}

fn answers(args: &[&str]) -> Vec<(Option<i32>, Duration)> {
    let r = &repo(
        "",
        "if(!src)throw 1;fs.existsSync('dist')&&fs.readdirSync('dist')",
    );
    r.put("src.mjs", "export default 1;");
    let text = fs::read_to_string(r.root.join("a.test.mjs")).unwrap();
    r.put("a.test.mjs", &format!("import src from './src.mjs';{text}"));
    r.put(".gitignore", "node_modules/\ndist/\nold/\n");
    fs::create_dir(r.root.join("dist")).unwrap();
    r.cli(&["start"], 0);
    r.cli(&["run", "--all", "--wait", "30000"], 0);
    let (over, mut all) = (&AtomicBool::new(false), vec![]);
    thread::scope(|s| {
        s.spawn(move || {
            for n in (0..).take_while(|_| !over.load(Relaxed)) {
                let text = format!("import {{it}} from 'vitest';it('works',()=>{{}});//{n}");
                r.put("b.test.mjs", &text);
                thread::sleep(MS(300));
            }
        });
        let ends = [End::Still; 6].into_iter();
        let ends = ends.chain([End::Renamed, End::Copied, End::Ignored]);
        for (n, how) in ends.enumerate() {
            // The first hides it, and so does the beginning of each later one.
            write(r, n, MS(if n == 0 { 13_000 } else { 2_000 }));
            if matches!(how, End::Ignored) {
                r.put(".gitignore", "node_modules/\ndist/\nold/\nnew/\n");
            }
            let writer = s.spawn(move || {
                write(r, n + 100, MS(1_000));
                end(&r.root, how);
                Instant::now()
            });
            let mut c = r.cmd(env!("CARGO_BIN_EXE_squeal"));
            let out = c.args(args).args(["--wait", "15000"]).output().unwrap();
            let done = Instant::now();
            let took = done.saturating_duration_since(writer.join().unwrap());
            let code = out.status.code();
            if code != Some(0) {
                println!("{}", String::from_utf8_lossy(&out.stdout));
            }
            let what = args[..2].join(" ");
            let ms = took.as_millis();
            println!("TABLE hidden, {how:?} | {what} | {n} | {code:?} | {ms} ms");
            all.push((code, took));
            thread::sleep(MS(1_500));
        }
        over.store(true, Relaxed);
    });
    r.stop();
    all
}

#[test]
#[ignore = "requires pnpm install"]
fn who_asks_while_a_folder_is_hidden_has_the_verdict_soon_after() {
    thread::scope(|s| {
        for args in ASKS {
            s.spawn(move || {
                // `b` is edited so often that it has no result for long, and `--all`
                // waits for that too. Nobody else may hear sooner that there is none.
                let (told, rest): (Vec<_>, Vec<_>) =
                    (answers(args).into_iter()).partition(|(code, _)| *code == Some(0));
                let soon = rest.iter().filter(|(_, took)| *took < MS(13_000)).count();
                let late = rest.len() - soon;
                // The one run that follows a rest at once can meet the end of the writing.
                assert!(soon <= 1, "{args:?}: {rest:?}");
                assert!(late == 0 || args[1] == "--all", "{args:?}: {rest:?}");
                // An edit can come between each look and its proof.
                let mut told: Vec<_> = told.into_iter().map(|(_, took)| took).collect();
                told.sort();
                let middle = told.get(told.len() / 2).copied().unwrap_or_default();
                // A request that begins while it is hidden asks for the run itself, or
                // the edits of `b` keep this from its run for twice as long.
                let within = MS(if args[1] == "tests" { 3_500 } else { 2_500 });
                let early = args[1] == "--all" || middle < within;
                assert!(early, "{args:?}: {middle:?}");
            });
        }
    });
}
