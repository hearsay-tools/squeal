//! 032-1356. With `HUNT_FIRST=1` one more test writes two files that
//! `squeal.config.json` declares as its own, and goes on after that. The engine
//! sees the writes while it runs. The step `writes` edits what the test reads,
//! and the test has to have its answer: a run that its own write ends begins
//! again, and then writes again.
use super::{DIRECTLY, Hunt, first, steps::Step, world};
use crate::random::Random;
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

pub const STEP: &Step = &Step {
    name: "writes",
    weight: 6,
    run: writes,
};
const SOURCE: &str = "src/written.mjs";
const TEST: &str = "w.test.mjs";
/// The first run makes it. The other one is there before, and a key asks for it.
const MADE: &str = ".build/own/made.txt";
const THERE: &str = ".build/own/there.txt";
const ANSWER: Duration = Duration::from_secs(60);

/// What `squeal.config.json` says of it, if it is asked for.
pub fn declared() -> String {
    if !first::asked() {
        return String::new();
    }
    let rule = |path: &str, created: bool| {
        format!(
            r#"{{"project":"","tests":["{TEST}"],"paths":["{path}"],"createdByRun":{created}}}"#
        )
    };
    let rules = [rule(MADE, true), rule(THERE, false)].join(",");
    let rules = match std::env::var("V").as_deref() {
        Ok("root") => rules.replace(".build/own/", "own-"),
        _ => rules,
    };
    format!(r#""runtimeFiles":[{rules}],"#)
}

/// One letter for each run. Not in a worktree, so no key depends on it.
fn said() -> PathBuf {
    std::env::temp_dir().join(format!("hunt-writes-{}", std::process::id()))
}

fn runs() -> u64 {
    fs::metadata(said()).map_or(0, |m| m.len())
}

pub fn create(root: &Path) {
    world::put(root, SOURCE, "export default 2;\n");
    let text = format!(
        "import v from './{SOURCE}';
test('t',async()=>{{if(!process.env.HUNT_PLAIN)fs.appendFileSync('{}','x');
for(const to of ['{MADE}','{THERE}'])fs.writeFileSync(to,String(process.hrtime.bigint()));
await new Promise(r=>setTimeout(r,700));even(v)}});\n",
        said().display()
    );
    let text = match std::env::var("V").as_deref() {
        Ok("made") => text.replace(&format!(",'{THERE}'"), ""),
        Ok("there") => text.replace(&format!("'{MADE}',"), ""),
        Ok("root") => text.replace(".build/own/", "own-"),
        _ => text,
    };
    world::put(root, TEST, &world::test(&text));
}

pub fn ignored(root: &Path) {
    world::put(root, THERE, "1");
    if std::env::var("V").as_deref() == Ok("root") {
        world::put(root, "own-there.txt", "1");
    }
}

fn writes(h: &mut Hunt, at: usize, r: &mut Random) -> String {
    let (value, n) = (r.of(&[2, 4, 6, 3]), h.fresh());
    let text = format!("export default {value}; // {n}\n");
    world::put(&h.root(at), SOURCE, &text);
    h.cold = None;
    h.trees[at].look();
    h.check(at, DIRECTLY, false);
    let (before, end) = (runs(), Instant::now() + ANSWER);
    let (mut seen, mut part) = (before, false);
    loop {
        h.trees[at].turn();
        let engine = h.trees[at].engine();
        part |= engine.partial_inventory();
        let files = engine.status().files;
        if files.iter().any(|f| f.file.path == TEST && f.current) {
            break;
        }
        if runs() > seen {
            seen = runs();
            h.trees[at].journal().engine_mut().reconcile();
        }
        if Instant::now() > end {
            let begun = runs() - before;
            let what = format!("NO ANSWER of a test that writes its own files, {begun} runs");
            h.found(&what, "after an edit of what it reads");
        }
    }
    let begun = (runs() - before) as usize;
    *h.counts
        .entry("runs of the test that writes".into())
        .or_default() += begun;
    if part {
        h.count("edits of it with a first part");
    }
    format!("source={value}, {begun} runs")
}
