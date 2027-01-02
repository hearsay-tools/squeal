//! 032-1356. With `HUNT_FIRST=1` five files are already a long list, so an edit
//! lists its nearest tests first. Nine more tests read one source, and the step
//! `burst` edits again and again before the rest is listed: the source, which
//! tests read it, and which of them exist.
use super::{DIRECTLY, Hunt, steps::Step, world};
use crate::random::Random;
use squeal_engine::assembly::Registration;
use std::{
    collections::BTreeSet,
    fs,
    path::Path,
    time::{Duration, Instant},
};

pub const STEP: &Step = &Step {
    name: "burst",
    weight: 10,
    run: burst,
};
const LONG: usize = 5;
const READERS: usize = 9;
const SOURCE: &str = "src/shared.mjs";

pub fn asked() -> bool {
    std::env::var("HUNT_FIRST").is_ok_and(|v| v == "1")
}

pub fn short(reg: &mut Registration) {
    if asked() {
        reg.whole_listing = LONG;
        reg.long_listing = 0;
    }
}

fn reader(i: usize) -> String {
    format!("s{i}.test.mjs")
}

fn reads() -> String {
    world::test("import v from './src/shared.mjs';\ntest('t',()=>even(v));\n")
}

pub fn create(root: &Path) {
    world::put(root, SOURCE, "export default 2;\n");
    for i in 0..READERS {
        world::put(root, &reader(i), &reads());
    }
}

/// One in two edits is of the source, and the others are of a test that reads it.
fn edit(h: &mut Hunt, at: usize, r: &mut Random) -> String {
    let (root, test, n) = (h.root(at), reader(r.below(READERS)), h.fresh());
    let to = root.join(&test);
    match r.below(6) {
        0 if to.exists() => {
            fs::remove_file(to).unwrap();
            format!("{test} goes")
        }
        1 => {
            let module = r.below(world::MODULES);
            world::put(&root, &test, &format!("{}// {n}\n", world::imports(module)));
            format!("{test} reads m{module}")
        }
        2 => {
            world::put(&root, &test, &format!("{}// {n}\n", reads()));
            format!("{test} reads the source")
        }
        _ => {
            let value = r.of(&[2, 4, 6, 3]);
            let text = format!("export default {value}; // {n}\n");
            world::put(&root, SOURCE, &text);
            format!("source={value}")
        }
    }
}

fn burst(h: &mut Hunt, at: usize, r: &mut Random) -> String {
    let (mut did, mut parts) = (vec![], Vec::<BTreeSet<String>>::new());
    for _ in 0..3 + r.below(5) {
        did.push(edit(h, at, r));
        h.cold = None; // It is kept for one disk, which is one step elsewhere.
        h.trees[at].look();
        h.check(at, DIRECTLY, false);
        let time = Duration::from_millis(r.of(&[50, 400, 1500, 3000]));
        let begun = Instant::now();
        while begun.elapsed() < time {
            h.trees[at].turn();
            let engine = h.trees[at].engine();
            if engine.partial_inventory() {
                let files = engine.status().files.into_iter();
                let part = files.map(|f| f.file.path).collect();
                if parts.last() != Some(&part) {
                    parts.push(part);
                }
            }
        }
        h.check(at, "within a burst", false);
    }
    let all: BTreeSet<_> = parts.iter().flatten().collect();
    let back = all.iter().filter(|f| comes_back(&parts, f)).count();
    for (what, n) in [
        ("first parts", parts.len()),
        ("tests in the first parts of a burst", all.len()),
        ("of them back after a part without them", back),
    ] {
        *h.counts.entry(what.into()).or_default() += n;
    }
    format!("{}; {} first parts", did.join(", "), parts.len())
}

fn comes_back(parts: &[BTreeSet<String>], file: &str) -> bool {
    let has: Vec<_> = parts.iter().map(|p| p.contains(file)).collect();
    has.iter()
        .skip_while(|h| !**h)
        .skip_while(|h| **h)
        .any(|h| *h)
}
