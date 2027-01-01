//! 032-1407. With `HUNT_GROUPS=1` the tests `p*` belong to two named checks.
//! A check runs four files at a time, and its batches share a runner process.
//! The step `batches` changes files while such a process is between two.
use super::{Hunt, steps::Step, world};
use crate::random::Random;
use std::{
    collections::BTreeMap,
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};

pub const STEP: &Step = &Step {
    name: "batches",
    weight: 8,
    run: batches,
};
const HALF: usize = world::MODULES / 2;
const BATCH: usize = 4;
/// One `p` test in so many reads the config.
const CONFIGURED: usize = 3;

pub fn asked() -> bool {
    std::env::var("HUNT_GROUPS").is_ok_and(|v| v == "1")
}

/// What `squeal.config.json` says of them, if they are asked for.
pub fn checks() -> String {
    if !asked() {
        return String::new();
    }
    let check = |name: &str, from: usize| {
        let files: Vec<_> = (from..from + HALF)
            .map(|i| format!(r#""p{i}.test.mjs""#))
            .collect();
        let files = files.join(",");
        format!(r#"{{"name":"{name}","at":"edit","runner":"vitest","tests":[{files}]}}"#)
    };
    format!(
        r#""checks":[{},{}],"#,
        check("first", 0),
        check("second", HALF)
    )
}

/// One line for each run of a `p` test: its runner process. Not in a worktree,
/// so no key depends on it.
fn said() -> PathBuf {
    std::env::temp_dir().join(format!("hunt-runs-{}", std::process::id()))
}

/// The end of the `p` test `i`, which writes that line. Some of them depend on
/// the config too, as `conf` does.
pub fn more(i: usize) -> String {
    if !asked() {
        return String::new();
    }
    let config = if i.is_multiple_of(CONFIGURED) {
        "test('c',()=>even(__CONF__));\n"
    } else {
        ""
    };
    let to = said();
    format!(
        "{config}if(!process.env.HUNT_PLAIN)fs.appendFileSync('{}',process.ppid+'\\n');\n",
        to.display()
    )
}

fn runs() -> Vec<String> {
    let text = fs::read_to_string(said()).unwrap_or_default();
    text.lines().map(str::to_owned).collect()
}

/// How many processes ran `p` tests, and how many of them more than a batch.
pub fn processes() -> (usize, usize) {
    let mut all = BTreeMap::<String, usize>::new();
    for process in runs() {
        *all.entry(process).or_default() += 1;
    }
    let _ = fs::remove_file(said());
    (all.len(), all.values().filter(|n| **n > BATCH).count())
}

/// Changes all files of a check, and some of them again when its first runs
/// have begun: the process may have read the old text.
fn batches(h: &mut Hunt, at: usize, r: &mut Random) -> String {
    let from = r.below(2) * HALF;
    let change = |h: &mut Hunt, module: usize, r: &mut Random| {
        let (value, note) = (r.of(&[2, 4, 6, 3]), h.fresh());
        let text = format!("export default {value}; // {note}\n");
        world::put(&h.root(at), &format!("src/m{module}.mjs"), &text);
    };
    (from..from + HALF).for_each(|module| change(h, module, r));
    let (before, wait) = (runs().len(), 1 + r.below(HALF));
    h.trees[at].look();
    let end = Instant::now() + Duration::from_secs(10);
    while runs().len() < before + wait && Instant::now() < end {
        h.trees[at].turn();
    }
    let began = runs().len() - before;
    let files = h.trees[at].engine().status().files;
    if began > 0 && files.iter().any(|f| !f.current) {
        h.count("edits between batches");
    }
    let again: Vec<_> = (0..3).map(|_| from + r.below(HALF)).collect();
    again.iter().for_each(|&module| change(h, module, r));
    // The process has the old config too.
    if r.below(3) == 0 {
        super::steps::config(h, at, r);
    }
    format!("all from m{from}, after {began} runs again {again:?}")
}
