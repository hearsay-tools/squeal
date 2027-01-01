use super::{Hunt, Random, Step, world};
use std::process::Command;

fn named(h: &mut Hunt, at: usize, r: &mut Random) -> String {
    let root = h.root(at);
    let value = r.of(&[3usize, 4, 5, 6]);
    let text = format!("{}// {}\n", world::config(value), h.fresh());
    world::put(&root, "vitest.config.mjs", &text);
    let names = ["conf.test.mjs".to_owned(), "list.test.mjs".to_owned()];
    let e = h.trees[at].journal().engine_mut();
    e.set_asked(true);
    e.raise(&names);
    // The shared hunt owns the writer. Exercise the real socket on a separate copy.
    let truth = world::truth(&root);
    let pass = names.iter().all(|n| truth[n]);
    let status = Command::new("python3").arg(std::env::var("NAMED_DRIVER").unwrap())
        .arg(&root).arg(if pass {"0"} else {"1"}).arg(value.to_string()).status().unwrap();
    assert!(status.success(), "named command failed in seed {}", h.seed);
    format!("wait for {names:?} after config={value}")
}
pub const STEPS: &[Step] = &[Step { name: "named", weight: 6, run: named }];
